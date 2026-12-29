//! Interactive, per-chat boards. Untrusted pages have no access to this dispatch path.
use super::Workspace;
use crate::agents::{
    chat::AgentChat,
    progress::{ProgressOverride, ProgressStep, StepState},
    session::AgentSession,
};
use crate::base::settings;
use flux_agent::{ImageAttachment, ToolOutput};
use flux_board::Document;
use gpui::{AppContext, Context, Entity, EntityId, Task, Window};
use serde_json::{Value, json};
use std::path::Path;

fn text<'a>(input: &'a Value, key: &str, max: usize) -> Result<&'a str, String> {
    input[key]
        .as_str()
        .filter(|v| !v.trim().is_empty() && v.len() <= max)
        .ok_or_else(|| format!("Expected {key} with 1 to {max} bytes."))
}

fn data(input: &Value) -> Result<Value, String> {
    input["data"]
        .as_object()
        .cloned()
        .map(Value::Object)
        .ok_or_else(|| "Expected a data object.".into())
}

pub(super) fn call(
    workspace: &mut Workspace,
    caller: EntityId,
    tool: &str,
    input: &Value,
    _window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let session = workspace
        .claude
        .read(cx)
        .session(caller)
        .ok_or("Unknown chat.")?
        .clone();
    if !settings::agents(cx).flux_tools
        || session.read(cx).is_subagent()
        || session.read(cx).is_flow()
    {
        return Err("Board tools require an interactive chat.".into());
    }
    let chat = workspace
        .claude_chat_subscriptions
        .iter()
        .find_map(|(chat, _)| (chat.read(cx).session() == &session).then(|| chat.clone()));
    if tool == "show_progress" {
        return progress(&chat.ok_or("No open chat for progress.")?, input, cx);
    }
    if (matches!(tool, "board_errors" | "board_dom" | "reload_board")
        || input["id"].as_str() == Some(flux_board::PREVIEW_ID))
        && !session.read(cx).allows_preview_data()
    {
        return Err("Local previews require ask-before-edits or plan mode.".into());
    }
    if matches!(tool, "board_errors" | "board_dom" | "reload_board") {
        return workspace.preview_tool(caller, tool, input, cx);
    }
    let id = text(input, "id", 128)?;
    if tool == "ask_on_board" && chat.is_none() {
        return Err("Open the chat before asking a question.".into());
    }
    let wide = chat
        .as_ref()
        .is_some_and(|chat| chat.read(cx).board_is_wide());
    if id == flux_board::PREVIEW_ID && tool != "board_snapshot" {
        return Err("Only the user can control the local preview.".into());
    }
    if tool == "show_board" {
        return show(&session, workspace.root(), id, input, wide, cx);
    }
    let board = session
        .read(cx)
        .board_deck()
        .boards()
        .iter()
        .find(|b| b.id() == id)
        .ok_or("Unknown board in this chat. Check the id. If you have the original page and data, restore them with show_board before retrying.")?;
    let result = match tool {
        "update_board" => {
            let value = data(input)?;
            let revision = session.update(cx, |s, cx| s.update_board(id, value, cx))?;
            ToolOutput::text(json!({"id":id,"revision":revision}).to_string())
        }
        "point_on_board" => {
            let selector = text(input, "selector", 512)?.to_owned();
            session.update(cx, |s, cx| s.point_on_board(Some(id), selector, wide, cx))?;
            ToolOutput::text("Pointer queued.")
        }
        "board_snapshot" => {
            let images = board
                .snapshot()
                .filter(|png| png.len() <= 4 * 1024 * 1024)
                .map(|png| ImageAttachment {
                    media_type: "image/png".into(),
                    data: png.to_vec().into(),
                });
            let info = json!({"tainted":true,"id":id,"revision":board.revision(),"ready":board.is_ready(),"page_error":board.last_error(),"snapshot":images.is_some()});
            ToolOutput::text(info.to_string()).with_images(images.into_iter().collect())
        }
        "ask_on_board" => return ask(workspace, &session, id, input, cx),
        _ => return Err("Unknown board tool.".into()),
    };
    Ok(Task::ready(result))
}

fn show(
    session: &Entity<AgentSession>,
    root: Option<&Path>,
    id: &str,
    input: &Value,
    wide: bool,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let title = text(input, "title", 512)?.to_string();
    let attention = input
        .get("attention")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let initial = if input.get("data").is_some() {
        data(input)?
    } else {
        json!({})
    };
    let read = match (input.get("html"), input.get("path")) {
        (Some(_), None) => {
            Task::ready(Ok(text(input, "html", Document::MAX_HTML_BYTES)?.to_owned()))
        }
        (None, Some(_)) => {
            let root = root.ok_or("A project is required.")?.to_owned();
            let relative = text(input, "path", 4096)?.to_owned();
            cx.background_spawn(async move { read_html(&root, Path::new(&relative)) })
        }
        _ => return Err("Supply exactly one of html or path.".into()),
    };
    let weak = session.downgrade();
    let id = id.to_owned();
    let root_key = root.map(|p| p.to_string_lossy().into_owned());
    Ok(cx.spawn(async move |_, cx| {
        let doc = match read.await.and_then(|html| Document::new(html, initial)) {
            Ok(doc) => doc,
            Err(error) => return ToolOutput::error(error),
        };
        match weak.update(cx, |s, cx| {
            let html = doc.html().to_owned();
            let result = s.show_board(id.clone(), title, doc, attention, wide, cx);
            if result.is_ok()
                && let Some(sid) = s.cli_id()
                && let Some(root_str) = root_key.as_deref()
            {
                let scope = flux_board::BoardPermissionScope::Chat {
                    project: root_str.to_owned(),
                    agent_id: s.agent_id().as_str().into(),
                    session_id: sid.into(),
                    board_id: id.clone(),
                };
                // Prune any persisted "Allow always" grants if the board HTML changed.
                let _ = flux_board::BoardPermissionsStore::open_default().load_for(&scope, &html);
            }
            result
        }) {
            Ok(Ok(revision)) => {
                flux_base::telemetry::record(flux_base::telemetry::Metric::BoardShow);
                flux_base::telemetry::record(flux_base::telemetry::Metric::FirstBoardShown);
                ToolOutput::text(json!({"id":id,"revision":revision,"status":"queued"}).to_string())
            }
            Ok(Err(message)) => ToolOutput::error(message),
            Err(_) => ToolOutput::error("Chat closed."),
        }
    }))
}

/// Never resolve a supplied path against the process directory or grant the view a file URL.
fn read_html(root: &Path, relative: &Path) -> Result<String, &'static str> {
    use std::io::Read;
    if !relative
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
        || !relative
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case("html") || x.eq_ignore_ascii_case("htm"))
    {
        return Err("Use a relative .html or .htm file in the project.");
    }
    let root = root.canonicalize().map_err(|_| "Project unavailable.")?;
    // Check components before canonicalization so junctions cannot redirect reads to a share.
    let mut candidate = root.clone();
    for component in relative.components() {
        #[cfg(windows)]
        if component.as_os_str().to_string_lossy().contains(':') {
            return Err("Invalid board file name.");
        }
        candidate.push(component);
        let meta = std::fs::symlink_metadata(&candidate).map_err(|_| "Board file unavailable.")?;
        if meta.file_type().is_symlink() {
            return Err("Board file must not traverse symlinks.");
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const REPARSE_POINT: u32 = 0x400;
            if meta.file_attributes() & REPARSE_POINT != 0 {
                return Err("Board file must not traverse reparse points.");
            }
        }
    }
    let file = candidate
        .canonicalize()
        .map_err(|_| "Board file unavailable.")?;
    if !file.starts_with(&root)
        || !file.is_file()
        || !file
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
    {
        return Err("Board file must be inside the project.");
    }
    let mut html = String::new();
    std::fs::File::open(file)
        .and_then(|f| {
            f.take(Document::MAX_HTML_BYTES as u64 + 1)
                .read_to_string(&mut html)
        })
        .map_err(|_| "Cannot read board HTML as UTF-8.")?;
    if html.len() > Document::MAX_HTML_BYTES {
        return Err("Board file exceeds 8 MiB.");
    }
    Ok(html)
}

fn progress(
    chat: &Entity<AgentChat>,
    input: &Value,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let steps = input["steps"]
        .as_array()
        .filter(|s| s.len() <= 50)
        .ok_or("Expected up to 50 steps.")?;
    if steps.is_empty() {
        chat.update(cx, |chat, cx| chat.clear_progress(cx));
        return Ok(Task::ready(ToolOutput::text("Cleared.")));
    }
    let mut list = Vec::new();
    for step in steps {
        let name = text(step, "name", 512)?.to_string();
        let state = match text(step, "state", 8)? {
            "next" => StepState::Next,
            "run" => StepState::Run,
            "done" => StepState::Done,
            "bad" => StepState::Bad,
            "stop" => StepState::Stop,
            _ => return Err("Invalid step state.".into()),
        };
        list.push(ProgressStep {
            name,
            state,
            note: None,
            agent: None,
            target: None,
        });
    }
    let title = input
        .get("title")
        .map(|_| text(input, "title", 512).map(String::from))
        .transpose()?;
    chat.update(cx, |chat, cx| {
        chat.set_progress(
            ProgressOverride {
                title,
                steps: Some(list),
                ..Default::default()
            },
            true,
            cx,
        )
    });
    Ok(Task::ready(ToolOutput::text("Progress updated.")))
}

fn ask(
    workspace: &mut Workspace,
    session: &Entity<AgentSession>,
    id: &str,
    input: &Value,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let question = text(input, "question", 512)?.to_owned();
    let choices = input["choices"]
        .as_array()
        .filter(|v| (2..=8).contains(&v.len()))
        .ok_or("Expected 2 to 8 choices.")?;
    let choices = choices
        .iter()
        .map(|v| {
            v.as_str()
                .filter(|s| !s.trim().is_empty() && s.len() <= 512)
                .map(String::from)
                .ok_or("Invalid choice.")
        })
        .collect::<Result<Vec<_>, _>>()?;
    workspace.board_question(session, id, question, choices, cx)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn board_files_stay_in_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let outside = dir.path().join("other.html");
        std::fs::write(&outside, "elsewhere").unwrap();
        std::fs::write(root.join("board.htm"), "hello").unwrap();
        assert_eq!(read_html(&root, Path::new("board.htm")), Ok("hello".into()));
        assert!(read_html(&root, &outside).is_err());
        assert!(read_html(&root, Path::new("../other.html")).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, root.join("link.html")).unwrap();
            assert!(read_html(&root, Path::new("link.html")).is_err());
            std::os::unix::fs::symlink(&root, root.join("alias")).unwrap();
            assert!(read_html(&root, Path::new("alias/board.htm")).is_err());
        }
    }
}
