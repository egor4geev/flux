//! A one-shot share to this chat's Flux Remote topic. Agent, board and file contents
//! cannot select the recipient or approve the operation. No workspace window is required.

use flux_agent::{Answer, Change, EntryKind, Pending, PendingKind, Status, ToolOutput, ToolState};
use flux_base::i18n::trf;
use flux_plugin::claude_remote::{ImageTarget, RemoteImage};
use gpui::{AppContext, Context};
use serde_json::Value;

use crate::api::CallEnd;
use crate::model::session::{AgentSession, RemotePhoto, SessionOrigin};
use crate::model::tools::REMOTE_PHOTO;
use crate::services::remote_photo::{prepare, read_photo};

const DISCONNECTED: &str = "Flux Remote is unavailable. Connect Flux Remote 0.4 or newer and link this chat to a topic first.";
const INVALID: &str =
    "Provide exactly one project-relative path or board_id and an optional caption.";

fn arguments(input: &Value) -> Result<(&str, bool, Option<String>), &'static str> {
    let fields = input.as_object().ok_or(INVALID)?;
    if fields
        .keys()
        .any(|k| !matches!(k.as_str(), "path" | "board_id" | "caption"))
    {
        return Err(INVALID);
    }
    let (source, board) = match (input.get("path"), input.get("board_id")) {
        (Some(Value::String(path)), None) => (path, false),
        (None, Some(Value::String(id))) => (id, true),
        _ => return Err(INVALID),
    };
    if source.trim().is_empty()
        || source.chars().count() > if board { 128 } else { 1024 }
        || source.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
    {
        return Err(INVALID);
    }
    let caption = match input.get("caption") {
        None => None,
        Some(Value::String(text)) if text.chars().count() <= 512 => {
            (!text.trim().is_empty()).then(|| text.trim().to_owned())
        }
        _ => return Err("Use a text caption of at most 512 characters."),
    };
    Ok((source, board, caption))
}

impl AgentSession {
    fn photo_session(&self) -> Option<&str> {
        if !matches!(self.origin, SessionOrigin::User)
            || self.is_private()
            || self.history_only
            || self.connection.is_none()
        {
            return None;
        }
        self.cli_id().filter(|id| !id.is_empty())
    }

    pub(in crate::model::session) fn start_remote_photo(
        &mut self,
        request: &str,
        input: &Value,
        tool_use_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Result<(), &'static str> {
        let session = self
            .photo_session()
            .ok_or("Only a live, non-private user chat can share photos.")?
            .to_owned();
        if !flux_base::settings::claude(cx).flux_tools {
            return Err("Flux tools are disabled.");
        }
        if self.remote_photo.is_some() || self.model.pending(request).is_some() {
            return Err("Wait for the current photo request to finish.");
        }
        let (source, board, caption) = arguments(input)?;
        let target = ImageTarget::for_plugin("flux.remote").ok_or(DISCONNECTED)?;
        let snapshot = if board {
            let page = self
                .board_deck()
                .boards()
                .iter()
                .find(|b| b.id() == source)
                .ok_or("Unknown board in this chat.")?;
            Some(
                page.snapshot()
                    .cloned()
                    .ok_or("No snapshot yet. Open the board and try again.")?,
            )
        } else {
            None
        };
        let mut subject = if board {
            trf("Board snapshot · {0}", &[&source])
        } else {
            trf("Photo · {0}", &[&source])
        };
        if let Some(text) = &caption {
            subject.push('\n');
            subject.push_str(text);
        }
        let cwd = self.options.cwd.clone();
        let source = source.to_owned();
        let work = cx.background_spawn(async move {
            match snapshot {
                Some(png) => prepare(&png, caption),
                None => prepare(&read_photo(&cwd, &source)?, caption),
            }
        });
        let id = request.to_owned();
        let tool_id = tool_use_id
            .map(str::to_owned)
            .or_else(|| {
                self.model.entries.iter().rev().find_map(|e| {
                    if let EntryKind::Tool(t) = &e.kind
                        && matches!(t.state, ToolState::Running | ToolState::Waiting)
                        && flux_agent::mcp::flux_tool(&t.name) == Some(REMOTE_PHOTO)
                    {
                        return Some(t.tool_use_id.clone());
                    }
                    None
                })
            })
            .unwrap_or_else(|| id.clone());
        let task = cx.spawn(async move |this, cx| {
            let result = work.await;
            _ = this.update(cx, |this, cx| {
                if this.has_remote_photo(&id) {
                    this.show_remote_photo(id, tool_id, subject, result, cx);
                }
            });
        });
        self.remote_photo = Some(RemotePhoto {
            request: request.into(),
            session,
            target,
            image: None,
            _prepare: task,
        });
        Ok(())
    }

    fn show_remote_photo(
        &mut self,
        id: String,
        tool_id: String,
        subject: String,
        result: Result<RemoteImage, &'static str>,
        cx: &mut Context<Self>,
    ) {
        let Some(call) = self.remote_photo.as_mut() else {
            return;
        };
        match result {
            Err(error) => {
                self.remote_photo = None;
                self.answer_tool(&id, ToolOutput::error(error), cx);
                return;
            }
            Ok(image) => call.image = Some(image),
        }
        if let Some(tool) = self.model.tool_mut(&tool_id) {
            tool.state = ToolState::Waiting;
        }
        self.model
            .pending
            .push(confirmation(id.clone(), tool_id, subject));
        self.model.status = Status::WaitingForUser;
        self.emit(
            vec![Change::PendingAdded(id), Change::Entries, Change::Status],
            cx,
        );
    }

    pub(in crate::model::session) fn has_remote_photo(&self, request: &str) -> bool {
        self.remote_photo
            .as_ref()
            .is_some_and(|p| p.request == request)
    }

    pub(in crate::model::session) fn answer_remote_photo(
        &mut self,
        request: &str,
        answer: Answer,
        cx: &mut Context<Self>,
    ) {
        if !self
            .model
            .pending(request)
            .is_some_and(|p| p.tool == REMOTE_PHOTO)
        {
            return;
        }
        let Some(call) = self.remote_photo.take() else {
            return;
        };
        let output = if !matches!(&answer, Answer::Allow { remember } if remember.is_empty()) {
            ToolOutput::error("Photo sharing declined. Do not retry without a new user request.")
        } else if self.photo_session() != Some(&call.session)
            || !flux_base::settings::claude(cx).flux_tools
        {
            ToolOutput::error("The chat changed. Nothing was shared.")
        } else if call
            .image
            .is_some_and(|image| call.target.enqueue(call.session, image))
        {
            ToolOutput::text(
                "Queued for Flux Remote. Only this chat’s linked topic can receive it. Delivery is not confirmed.",
            )
        } else {
            ToolOutput::error(DISCONNECTED)
        };
        let changes = self.model.resolve(request, &answer);
        self.emit(changes, cx);
        self.answer_tool(request, output, cx);
    }

    pub(in crate::model::session) fn cancel_remote_photo(
        &mut self,
        end: CallEnd,
        cx: &mut Context<Self>,
    ) {
        let Some(call) = self.remote_photo.take() else {
            return;
        };
        let deny = Answer::Deny {
            message: String::new(),
            interrupt: false,
        };
        let changes = self.model.resolve(&call.request, &deny);
        self.emit(changes, cx);
        if end != CallEnd::Withdrawn {
            self.answer_tool(
                &call.request,
                ToolOutput::error("Photo sharing cancelled."),
                cx,
            );
        }
    }
}

fn confirmation(id: String, tool_use_id: String, subject: String) -> Pending {
    Pending {
        id,
        tool_use_id,
        tool: REMOTE_PHOTO.into(),
        display_name: "Flux Remote".into(),
        description: Some(subject),
        input: Value::Null,
        kind: PendingKind::Tool,
        suggestions: Vec::new(),
        permission_options: Vec::new(),
        blocked_path: None,
        reason: None,
        default_to_no: true,
        suppress_always_allow: true,
        from_agent: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn share_has_one_source_and_no_recipient_or_bypass_argument() {
        for reject in [
            json!({}),
            json!({"path":""}),
            json!({"path":"\u{202e}gnp"}),
            json!({"board_id":"x","path":"a"}),
            json!({"path":"a","session_id":"other"}),
            json!({"board_id":"b","approved":true}),
            json!({"path":"a","chat_id":7}),
            json!({"path":"a","caption":"a".repeat(513)}),
            json!({"board_id":"x","caption":false}),
        ] {
            assert!(arguments(&reject).is_err(), "{reject}");
        }
        assert_eq!(
            arguments(&json!({"path":"shots/a.png","caption":" hello "})).unwrap(),
            ("shots/a.png", false, Some("hello".into()))
        );
        assert_eq!(
            arguments(&json!({"board_id":"screen"})).unwrap(),
            ("screen", true, None)
        );
    }

    #[test]
    fn photo_confirmation_is_one_time_and_defaults_to_no() {
        let p = confirmation("call".into(), "step".into(), "photo.jpg\nExample".into());
        assert!(p.default_to_no && p.suppress_always_allow && p.suggestions.is_empty());
        assert_eq!(
            crate::cards::tool_details(&p, std::path::Path::new(".")).0,
            p.description
        );
        assert!(p.input.is_null());
    }
}
