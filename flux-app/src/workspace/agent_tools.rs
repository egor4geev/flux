//! Flux's tools for Claude (part 9.2, wiki ADR-030): the `flux` MCP server of every session
//! ([`crate::agents::session`]) offers them, the window runs them. What the IDE knows and the
//! terminal CLI doesn't: the problems the language servers find, definitions, usages, types and
//! symbols from the servers already running, the files open in the editor; and a file to show the
//! user. They only read (and open a tab), so they run without a permission card.
//!
//! After an edit of Claude, [`after_edit`] waits briefly for the file's language server and tells
//! Claude the new errors (Settings → Claude Code → "Tell Claude about new problems…"), as the IDE
//! integrations of Claude Code do.
//!
//! A file nobody has open is opened on its servers in the background (`LspStore::open_background`)
//! for as long as it is among the last few used; the answer waits for the server a few seconds.
//! `open_file` shows the file in a tab but leaves the keyboard where it was (the chat's field); when
//! a chat is the active editor tab, the file's tab opens behind it, so the chat stays in sight.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use flux_agent::ToolOutput;
use flux_core::Rope;
use flux_lsp::lsp_types::request::{
    GotoDefinition, HoverRequest, References, WorkspaceSymbolRequest,
};
use flux_lsp::lsp_types::{
    GotoDefinitionParams, HoverParams, OneOf, ReferenceContext, ReferenceParams,
    TextDocumentIdentifier, TextDocumentPositionParams, WorkspaceSymbolParams,
};
use flux_lsp::{LanguageServer, lsp_types, position};
use futures::channel::oneshot;
use gpui::{App, AsyncApp, Context, Entity, Task, Window};
use serde_json::Value;

use super::Workspace;
use crate::agents::tools::{
    Problem, Query, diagnostics_text, document_problems, format_symbols, hover_text, line_col,
    new_errors_note, normalized, one_file, open_request, places_heading, requested_path,
    resolve_position, shown, sort_problems, sorted_places, symbol_query, word_at, write_open_file,
    write_place,
};
use crate::editor::Editor;
use crate::editor::diagnostics::{KnownFile, Severity};
use crate::editor::locations::{self, NavTarget};
use crate::editor::lsp::{FileServers, LspStore};
use crate::editor::navigation::canonical;

/// Runs a tool Claude called ([`crate::agents::AgentStoreEvent::ToolCall`]).
pub(super) fn call(
    workspace: &mut Workspace,
    caller: gpui::EntityId,
    tool: &str,
    input: &Value,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Task<ToolOutput> {
    let result = match tool {
        name if crate::agents::tools::is_subagent_tool(name) => {
            super::subagent_tools::call(workspace, caller, name, input, window, cx)
        }
        "get_diagnostics" => get_diagnostics(workspace, input, cx),
        "open_file" => open_file(workspace, input, window, cx),
        "get_open_files" => Ok(Task::ready(ToolOutput::text(get_open_files(workspace, cx)))),
        "find_definition" => navigate(workspace, Query::Definition, input, cx),
        "find_usages" => navigate(workspace, Query::Usages, input, cx),
        "symbol_info" => navigate(workspace, Query::Info, input, cx),
        "search_symbols" => search_symbols(workspace, input, cx),
        tool => Err(format!("Flux has no tool {tool}.")),
    };
    result.unwrap_or_else(|error| Task::ready(ToolOutput::error(error)))
}

/// How long `get_diagnostics` waits for the problems of a file it just opened.
const DIAGNOSTICS_WAIT: Duration = Duration::from_secs(3);

fn editor_problems(editor: &Editor) -> Vec<Problem> {
    let text = editor.document().text();
    document_problems(text, editor.diagnostics())
}

/// The problems known for every file: open documents, then the files only the servers checked.
fn all_problems(workspace: &Workspace, cx: &App) -> Vec<(PathBuf, Vec<Problem>)> {
    let mut files: Vec<(PathBuf, Vec<Problem>)> = Vec::new();
    for (path, known) in
        crate::editor::diagnostics::known_files(workspace.editors(cx), &workspace.lsp, cx)
    {
        let problems: Vec<Problem> = match known {
            KnownFile::Open(editor) => editor_problems(editor.read(cx)),
            KnownFile::Published(diagnostics) => diagnostics
                .iter()
                .map(Problem::from_lsp)
                .filter(|problem| problem.severity() != Severity::Hint)
                .collect(),
        };
        if !problems.is_empty() {
            files.push((path, problems));
        }
    }
    sort_problems(&mut files);
    files
}

fn get_diagnostics(
    workspace: &mut Workspace,
    input: &Value,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let root = workspace.root().map(Path::to_path_buf);
    if input["path"]
        .as_str()
        .is_none_or(|path| path.trim().is_empty())
    {
        let files = all_problems(workspace, cx);
        let running = workspace.lsp.read(cx).running_servers();
        let text = diagnostics_text(&files, running.is_empty(), root.as_deref());
        return Ok(Task::ready(ToolOutput::text(text)));
    }
    let path = resolve_path(root.as_deref(), input)?;
    let shown_path = shown(&path, root.as_deref());
    // An open document: the editor has the problems of its text (unsaved changes included).
    if let Some(editor) = editor_for(workspace, &path, cx) {
        let lsp = workspace.lsp.read(cx);
        if lsp.file_server(&path, cx).is_none() {
            return Err(server_problem(lsp, &path, &shown_path));
        }
        let problems = editor_problems(editor.read(cx));
        return Ok(Task::ready(ToolOutput::text(one_file(
            &shown_path,
            &path,
            problems,
            root.as_deref(),
        ))));
    }
    let lsp = workspace.lsp.clone();
    let opened_before = lsp.read(cx).file_server(&path, cx).is_some();
    let known = || {
        lsp.read(cx)
            .unopened_diagnostics()
            .into_iter()
            .filter(|(known, ..)| *known == path)
            .flat_map(|(_, _, diagnostics)| diagnostics)
            .collect::<Vec<_>>()
    };
    if opened_before {
        let problems = known().iter().map(Problem::from_lsp).collect();
        return Ok(Task::ready(ToolOutput::text(one_file(
            &shown_path,
            &path,
            problems,
            root.as_deref(),
        ))));
    }
    let waiter = lsp.update(cx, |lsp, _| lsp.wait_diagnostics(&path));
    let server = file_server(workspace, &path, cx)?;
    Ok(cx.spawn(async move |_, cx| {
        if let Err(error) = server.await {
            return ToolOutput::error(error);
        }
        let reported = wait(waiter, DIAGNOSTICS_WAIT, cx).await;
        let problems: Vec<Problem> = lsp
            .read_with(cx, |lsp, _| {
                lsp.unopened_diagnostics()
                    .into_iter()
                    .filter(|(known, ..)| *known == path)
                    .flat_map(|(_, _, diagnostics)| diagnostics)
                    .map(|diagnostic| Problem::from_lsp(&diagnostic))
                    .filter(|problem| problem.severity() != Severity::Hint)
                    .collect()
            })
            .unwrap_or_default();
        if !reported && problems.is_empty() {
            return ToolOutput::text(format!(
                "The language server hasn't reported on {shown_path} yet (it may still be \
                 indexing the project); try again shortly."
            ));
        }
        ToolOutput::text(one_file(&shown_path, &path, problems, root.as_deref()))
    }))
}

/// How long the edit hook waits for the problems of the new text, then for a second report
/// (rust-analyzer reports its own analysis, then `cargo check`).
const AFTER_EDIT_WAIT: Duration = Duration::from_millis(2500);

const SETTLE_WAIT: Duration = Duration::from_millis(300);

// --- After an edit ---

/// Counts current LSP errors across `paths` when at least one file is served by an active LSP.
pub(super) fn count_errors_in_files(
    workspace: &Workspace,
    paths: &[PathBuf],
    cx: &App,
) -> Option<usize> {
    let lsp = &workspace.lsp;
    let mut served_any = false;
    let mut errors = 0usize;
    for path in paths {
        if !lsp.read(cx).serves(path) {
            continue;
        }
        served_any = true;
        let norm = normalized(path);
        let problems = match editor_for(workspace, &norm, cx) {
            Some(editor) => editor_problems(editor.read(cx)),
            None => known_problems(lsp, &norm, cx),
        };
        errors += problems
            .into_iter()
            .filter(|p| p.severity() == Severity::Error)
            .count();
    }
    served_any.then_some(errors)
}

/// After an edit of Claude to `path`: the errors its language server now reports there that weren't
/// there before, as a note for Claude; `None` — none, no server, the document has unsaved changes of
/// the user, or the setting is off.
pub(super) fn after_edit(
    workspace: &mut Workspace,
    path: &Path,
    cx: &mut Context<Workspace>,
) -> Task<Option<String>> {
    if !crate::base::settings::claude(cx).report_problems {
        return Task::ready(None);
    }
    let lsp = workspace.lsp.clone();
    if !lsp.read(cx).serves(path) {
        return Task::ready(None);
    }
    let path = normalized(path);
    let root = workspace.root().map(Path::to_path_buf);
    let editor = editor_for(workspace, &path, cx);
    // The errors of the text before the edit.
    let before: Vec<Problem> = match &editor {
        Some(editor) => editor_problems(editor.read(cx)),
        None => known_problems(&lsp, &path, cx),
    }
    .into_iter()
    .filter(|problem| problem.severity() == Severity::Error)
    .collect();
    // The new text reaches the servers: the open document takes it now (as `sync_documents`
    // would a moment later), a background copy is told, an unopened file is opened.
    match &editor {
        Some(editor) => {
            if editor.read(cx).document().is_modified() {
                return Task::ready(None);
            }
            let Ok(content) = std::fs::read_to_string(&path) else {
                return Task::ready(None);
            };
            let mtime = crate::editor::file_mtime(&path);
            editor.update(cx, |editor, cx| {
                if editor.document().text() != content.as_str() {
                    editor.reload(&content, cx);
                }
                editor.set_disk_mtime(mtime);
            });
            if lsp.read(cx).file_server(&path, cx).is_none() {
                return Task::ready(None);
            }
        }
        None => {
            let refreshed = lsp.update(cx, |lsp, cx| lsp.refresh_background(&path, cx));
            if !refreshed && !lsp.update(cx, |lsp, cx| lsp.open_background(&path, cx)) {
                return Task::ready(None);
            }
        }
    }
    let waiter = lsp.update(cx, |lsp, _| lsp.wait_diagnostics(&path));
    cx.spawn(async move |this, cx| {
        if !wait(waiter, AFTER_EDIT_WAIT, cx).await {
            return None;
        }
        // A second report may follow at once (rust-analyzer: its analysis, then `cargo check`).
        let second = lsp.update(cx, |lsp, _| lsp.wait_diagnostics(&path)).ok()?;
        wait(second, SETTLE_WAIT, cx).await;
        let after: Vec<Problem> = this
            .update(cx, |workspace, cx| match editor_for(workspace, &path, cx) {
                Some(editor) => editor_problems(editor.read(cx)),
                None => known_problems(&lsp, &path, cx),
            })
            .ok()?
            .into_iter()
            .filter(|problem| problem.severity() == Severity::Error)
            .collect();
        new_errors_note(&shown(&path, root.as_deref()), &before, &after)
    })
}

/// The problems the servers published for a file no editor has open.
fn known_problems(lsp: &Entity<LspStore>, path: &Path, cx: &App) -> Vec<Problem> {
    lsp.read(cx)
        .unopened_diagnostics()
        .into_iter()
        .filter(|(known, ..)| known == path)
        .flat_map(|(_, _, diagnostics)| diagnostics)
        .map(|diagnostic| Problem::from_lsp(&diagnostic))
        .collect()
}

/// How long a tool waits for a file's language server: to start, to open the file, to report.
const SERVER_WAIT: Duration = Duration::from_secs(5);

/// How often a tool looks whether the server is there yet.
const POLL: Duration = Duration::from_millis(100);

/// The file a tool names: relative to the project root or absolute; it must exist.
fn resolve_path(root: Option<&Path>, input: &Value) -> Result<PathBuf, String> {
    let (given, path) = requested_path(root, input)?;
    if path.is_dir() {
        return Err(format!("{given} is a folder, not a file."));
    }
    if !path.is_file() {
        return Err(format!("There is no file {given}."));
    }
    Ok(normalized(&path))
}

/// The text of an open document (with its unsaved changes), by canonical path.
fn open_texts(workspace: &Workspace, cx: &App) -> HashMap<PathBuf, Rope> {
    workspace
        .editors(cx)
        .into_iter()
        .filter_map(|editor| {
            let editor = editor.read(cx);
            Some((
                canonical(editor.document().path()?),
                editor.document().text().clone(),
            ))
        })
        .collect()
}

fn editor_for(workspace: &Workspace, path: &Path, cx: &App) -> Option<Entity<Editor>> {
    let key = canonical(path);
    workspace
        .editors(cx)
        .into_iter()
        .find(|editor| editor.read(cx).document().path().map(canonical) == Some(key.clone()))
}

/// Waits for `receiver` at most `timeout`: `true` — it came.
async fn wait(receiver: oneshot::Receiver<()>, timeout: Duration, cx: &mut AsyncApp) -> bool {
    let timer = cx.background_executor().timer(timeout);
    matches!(
        futures::future::select(receiver, timer).await,
        futures::future::Either::Left((Ok(()), _))
    )
}

/// Why a file's server can't answer, for the model.
fn server_problem(lsp: &LspStore, path: &Path, shown_path: &str) -> String {
    match lsp.file_waiting(path) {
        Some(FileServers::Starting(name)) => {
            format!("{name} is still starting for {shown_path}; try again in a moment.")
        }
        Some(FileServers::Missing(name)) => {
            format!("{name} is not installed, so Flux can't answer.")
        }
        Some(FileServers::Failed(name, reason)) => format!("{name} stopped: {reason}"),
        None if !lsp.serves(path) => {
            format!("Flux has no language server for {shown_path}.")
        }
        None => format!("The language server hasn't opened {shown_path} yet; try again."),
    }
}

/// A file's main server and the file's URI on it, or why there is none.
type FileServer = Result<(LanguageServer, lsp_types::Uri), String>;

/// The main server of `path` with the file open on it: an open editor's, or the file opened in the
/// background, waiting up to [`SERVER_WAIT`] for the server to start.
fn file_server(
    workspace: &mut Workspace,
    path: &Path,
    cx: &mut Context<Workspace>,
) -> Result<Task<FileServer>, String> {
    let lsp = workspace.lsp.clone();
    let root = workspace.root().map(Path::to_path_buf);
    let shown_path = shown(path, root.as_deref());
    if !lsp.read(cx).serves(path) {
        return Err(format!("Flux has no language server for {shown_path}."));
    }
    if let Some(found) = lsp.read(cx).file_server(path, cx) {
        return Ok(Task::ready(Ok(found)));
    }
    if editor_for(workspace, path, cx).is_none()
        && !lsp.update(cx, |lsp, cx| lsp.open_background(path, cx))
    {
        return Err(format!(
            "Flux can't open {shown_path} on its language server (too big?)."
        ));
    }
    let path = path.to_path_buf();
    Ok(cx.spawn(async move |_, cx| {
        let started = std::time::Instant::now();
        loop {
            let found = lsp.read_with(cx, |lsp, cx| lsp.file_server(&path, cx));
            match found {
                Ok(Some(found)) => return Ok(found),
                Ok(None) => {}
                Err(_) => return Err("The window is closing.".to_string()),
            }
            let gave_up = lsp
                .read_with(cx, |lsp, _| {
                    matches!(
                        lsp.file_waiting(&path),
                        Some(FileServers::Missing(_) | FileServers::Failed(..))
                    )
                })
                .unwrap_or(true);
            if gave_up || started.elapsed() > SERVER_WAIT {
                return Err(lsp
                    .read_with(cx, |lsp, _| server_problem(lsp, &path, &shown_path))
                    .unwrap_or_default());
            }
            cx.background_executor().timer(POLL).await;
        }
    }))
}

const MAX_PLACES: usize = 100;

fn navigate(
    workspace: &mut Workspace,
    query: Query,
    input: &Value,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let root = workspace.root().map(Path::to_path_buf);
    let path = resolve_path(root.as_deref(), input)?;
    // The text the server has: the editor's, or the disk's for a background copy.
    let text = match editor_for(workspace, &path, cx) {
        Some(editor) => editor.read(cx).document().text().clone(),
        None => Rope::from_str(
            &std::fs::read_to_string(&path)
                .map_err(|error| format!("Can't read the file: {error}"))?,
        ),
    };
    let at = resolve_position(&text, input)?;
    let lsp_position = position::to_lsp(&text, at);
    let server = file_server(workspace, &path, cx)?;
    let texts = open_texts(workspace, cx);
    let symbol = word_at(&text, at);
    let (line, column) = line_col(&text, at);
    let shown_path = shown(&path, root.as_deref());
    Ok(cx.spawn(async move |_, cx| {
        let (server, uri) = match server.await {
            Ok(found) => found,
            Err(error) => return ToolOutput::error(error),
        };
        let document = TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri },
            position: lsp_position,
        };
        let name = symbol
            .clone()
            .unwrap_or_else(|| format!("{shown_path}:{line}:{column}"));
        let targets = match query {
            Query::Info => {
                let response = server
                    .request::<HoverRequest>(HoverParams {
                        text_document_position_params: document,
                        work_done_progress_params: Default::default(),
                    })
                    .await;
                return match response {
                    Ok(Some(hover)) => match hover_text(hover.contents) {
                        Some(info) => ToolOutput::text(format!(
                            "`{name}` at {shown_path}:{line}:{column}:\n\n{info}"
                        )),
                        None => ToolOutput::text(format!(
                            "The language server knows nothing about `{name}` there."
                        )),
                    },
                    Ok(None) => ToolOutput::text(format!(
                        "The language server knows nothing about `{name}` at {shown_path}:{line}:{column}."
                    )),
                    Err(error) => ToolOutput::error(format!("{}: {error}", server.name())),
                };
            }
            Query::Definition => server
                .request::<GotoDefinition>(GotoDefinitionParams {
                    text_document_position_params: document,
                    work_done_progress_params: Default::default(),
                    partial_result_params: Default::default(),
                })
                .await
                .map(locations::from_definition),
            Query::Usages => server
                .request::<References>(ReferenceParams {
                    text_document_position: document,
                    work_done_progress_params: Default::default(),
                    partial_result_params: Default::default(),
                    context: ReferenceContext {
                        include_declaration: false,
                    },
                })
                .await
                .map(|locations| locations::from_locations(locations.unwrap_or_default())),
        };
        let targets = match targets {
            Ok(targets) => targets,
            Err(error) => return ToolOutput::error(format!("{}: {error}", server.name())),
        };
        if targets.is_empty() {
            return ToolOutput::text(match query {
                Query::Definition => {
                    format!("The language server found no definition of `{name}`.")
                }
                _ => format!("The language server found no usages of `{name}`."),
            });
        }
        let what = places_heading(query, &name, &targets);
        let places = cx
            .background_executor()
            .spawn(async move { format_places(&targets, &texts, root.as_deref()) })
            .await;
        ToolOutput::text(format!("{what}\n{places}"))
    }))
}

/// Places with their code: `path:line:column  code`, ordered by file and position; open
/// documents' text from `texts`, others read from disk.
fn format_places(
    targets: &[NavTarget],
    texts: &HashMap<PathBuf, Rope>,
    root: Option<&Path>,
) -> String {
    let sorted = sorted_places(targets);
    let mut read: HashMap<PathBuf, Option<Rope>> = HashMap::new();
    let mut out = String::new();
    for (index, target) in sorted.iter().enumerate() {
        if index == MAX_PLACES {
            let _ = writeln!(out, "… {} more", sorted.len() - index);
            break;
        }
        let key = canonical(&target.path);
        let text = match texts.get(&key) {
            Some(text) => Some(text.clone()),
            None => read
                .entry(key)
                .or_insert_with(|| {
                    std::fs::read_to_string(&target.path)
                        .ok()
                        .map(|text| Rope::from_str(&text))
                })
                .clone(),
        };
        write_place(&mut out, target, text, root);
    }
    out
}

// --- open_file ---

fn open_file(
    workspace: &mut Workspace,
    input: &Value,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let root = workspace.root().map(Path::to_path_buf);
    let path = resolve_path(root.as_deref(), input)?;
    let (line, column, end, text) = open_request(input, &path, root.as_deref());
    let select = move |editor: &Entity<Editor>, cx: &mut App| {
        let Some(line) = line else {
            return;
        };
        editor.update(cx, |editor, cx| {
            let start = editor.position(line - 1, column - 1);
            let end = match end {
                Some((end_line, end_column)) => {
                    editor.position(end_line - 1, end_column.map_or(usize::MAX, |c| c - 1))
                }
                None => start,
            };
            editor.select_range(start..end.max(start), cx);
        });
    };
    // A chat in an editor tab in front stays in front (part 10.2): the file waits in the tab
    // next to it.
    if workspace.chat_in_front() {
        workspace.open_behind(path, window, cx, select);
        let text = format!("{text} Its tab is next to the user's chat, which stays in front.");
        return Ok(Task::ready(ToolOutput::text(text)));
    }
    // The keyboard stays where it was (the chat's field): the user reads the file while answering.
    workspace.open_and(path, false, window, cx, move |workspace, cx| {
        if let Some(editor) = workspace.active_editor() {
            select(&editor, cx);
        }
    });
    Ok(Task::ready(ToolOutput::text(text)))
}

// --- get_open_files ---

fn get_open_files(workspace: &Workspace, cx: &App) -> String {
    let root = workspace.root();
    let active = workspace.active_editor();
    let mut editors = workspace.editors(cx);
    // The active one first.
    if let Some(active) = &active
        && let Some(at) = editors.iter().position(|editor| editor == active)
    {
        let editor = editors.remove(at);
        editors.insert(0, editor);
    }
    if editors.is_empty() {
        return "No files are open in the editor.".into();
    }
    let mut out = String::from("Files open in the editor (the active one first):\n");
    for editor in &editors {
        let is_active = active.as_ref() == Some(editor);
        let editor = editor.read(cx);
        write_open_file(&mut out, editor.document(), is_active, root);
    }
    out
}

// --- search_symbols ---

fn search_symbols(
    workspace: &mut Workspace,
    input: &Value,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let query = symbol_query(input)?;
    let root = workspace.root().map(Path::to_path_buf);
    let servers = workspace.lsp.read(cx).running_servers();
    let servers: Vec<LanguageServer> = servers
        .into_iter()
        .filter(|server| {
            server.capabilities().is_some_and(|capabilities| {
                matches!(
                    capabilities.workspace_symbol_provider,
                    Some(OneOf::Left(true) | OneOf::Right(_))
                )
            })
        })
        .collect();
    if servers.is_empty() {
        return Err(
            "No language server that searches symbols is running yet: open a file of the \
            project (or ask `get_diagnostics` for one) to start its server."
                .into(),
        );
    }
    Ok(cx.spawn(async move |_, _| {
        let requests: Vec<_> = servers
            .iter()
            .map(|server| {
                server.request::<WorkspaceSymbolRequest>(WorkspaceSymbolParams {
                    query: query.clone(),
                    work_done_progress_params: Default::default(),
                    partial_result_params: Default::default(),
                })
            })
            .collect();
        let answers = futures::future::join_all(requests).await;
        format_symbols(answers, &query, root.as_deref())
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn paths_are_relative_to_the_root_and_must_exist() {
        let dir = std::env::temp_dir().join(format!("flux-claude-tools-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/lib.rs"), "").unwrap();
        let input = |path: &str| json!({ "path": path });
        assert_eq!(
            resolve_path(Some(&dir), &input("src/lib.rs")),
            Ok(dir.join("src/lib.rs"))
        );
        assert_eq!(
            resolve_path(Some(&dir), &input("./src/../src/lib.rs")),
            Ok(dir.join("src/lib.rs"))
        );
        assert_eq!(
            resolve_path(Some(&dir), &input("src/nope.rs")),
            Err("There is no file src/nope.rs.".into())
        );
        assert!(
            resolve_path(Some(&dir), &input("src"))
                .unwrap_err()
                .contains("folder")
        );
        assert_eq!(shown(&dir.join("src/lib.rs"), Some(&dir)), "src/lib.rs");
        assert_eq!(
            shown(Path::new("/elsewhere/a.rs"), Some(&dir)),
            "/elsewhere/a.rs"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn places_show_their_code() {
        let texts = HashMap::from([(
            canonical(Path::new("/p/src/lib.rs")),
            Rope::from_str("pub fn total() -> u32 {\n    1\n}\n"),
        )]);
        let target = |line: u32, character: u32| NavTarget {
            path: PathBuf::from("/p/src/lib.rs"),
            range: lsp_types::Range::new(
                lsp_types::Position::new(line, character),
                lsp_types::Position::new(line, character + 5),
            ),
        };
        assert_eq!(
            format_places(&[target(1, 4), target(0, 7)], &texts, Some(Path::new("/p"))),
            "src/lib.rs:1:8  pub fn total() -> u32 {\nsrc/lib.rs:2:5  1\n"
        );
    }
}
