//! Preview diagnostics are untrusted, bounded and scoped to the current native view.
use super::{Workspace, structs::live_board::LiveBoard};
use crate::agents::chat::AgentChat;
use flux_agent::ToolOutput;
use flux_web::Command;
use futures::{
    channel::oneshot,
    future::{Either, select},
};
use gpui::{Context, Entity, EntityId, Task};
use serde_json::{Value, json};
use std::time::Duration;

impl LiveBoard {
    pub(super) fn record_diagnostic(&mut self, line: String) {
        if self.document.preview().is_none() {
            return;
        }
        if self.diagnostics.len() >= 32 {
            self.diagnostics.pop_front();
        }
        self.diagnostics.push_back(line.chars().take(384).collect());
    }

    fn inspect(
        &mut self,
        selector: Option<&str>,
        x: f32,
        y: f32,
        cx: &mut Context<Workspace>,
    ) -> Result<Task<Option<String>>, String> {
        if (selector.is_some() && self.document.preview().is_none()) || !self.ready {
            return Err("Local preview is not ready.".into());
        }
        let (tx, rx) = oneshot::channel();
        self.inspection_id = self.inspection_id.wrapping_add(1).max(1);
        self.page.send(Command::Inspect {
            id: self.inspection_id,
            selector,
            x,
            y,
        })?;
        self.inspection = Some(tx);
        let timeout = cx.background_executor().timer(Duration::from_secs(2));
        Ok(cx.spawn(
            async move |_, _| match select(rx, Box::pin(timeout)).await {
                Either::Left((r, _)) => r.ok(),
                Either::Right(_) => None,
            },
        ))
    }
}

impl Workspace {
    pub(super) fn inspect_spot(
        &mut self,
        chat: &Entity<AgentChat>,
        revision: u64,
        x: f32,
        y: f32,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = self
            .live_board
            .as_mut()
            .filter(|l| l.owner == chat.read(cx).session().entity_id() && l.revision == revision)
        else {
            return;
        };
        let Ok(result) = live.inspect(None, x, y, cx) else {
            return;
        };
        let token = live.inspection_id;
        let epoch = self.board_epoch;
        let target = chat.downgrade();
        cx.spawn(async move |weak, cx| {
            let Some(payload) = result.await else {
                return;
            };
            let _ = weak.update(cx, |ws, cx| {
                if ws.board_epoch == epoch
                    && ws
                        .live_board
                        .as_ref()
                        .is_some_and(|l| l.revision == revision && l.inspection_id == token)
                {
                    let _ = target.update(cx, |chat, cx| {
                        chat.preview_element(revision, x, y, payload, cx)
                    });
                }
            });
        })
        .detach();
    }

    pub(super) fn preview_tool(
        &mut self,
        caller: EntityId,
        tool: &str,
        input: &Value,
        cx: &mut Context<Self>,
    ) -> Result<Task<ToolOutput>, String> {
        let live = self
            .live_board
            .as_mut()
            .filter(|l| l.owner == caller && l.document.preview().is_some())
            .ok_or("Ask the user to open a local site from the board menu first.")?;
        let session = live.session.upgrade().ok_or("Closed chat.")?;
        let deck = session.read(cx).board_deck();
        if !deck.is_open()
            || !deck
                .current()
                .is_some_and(|b| b.revision() == live.revision && b.id() == live.id)
        {
            return Err("Local preview is not active.".into());
        }
        match tool {
            "board_errors" => {
                let mut lines = live.diagnostics.iter().rev().take(16).collect::<Vec<_>>();
                lines.reverse();
                while serde_json::to_string(&lines).is_ok_and(|s| s.len() > 7900) {
                    lines.remove(0);
                }
                Ok(Task::ready(ToolOutput::text(
                    json!({"tainted":true,"diagnostics":lines}).to_string(),
                )))
            }
            "board_dom" => {
                let selector = input["selector"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty() && s.len() <= 512)
                    .ok_or("Expected a CSS selector up to 512 bytes.")?;
                let inspect = live.inspect(Some(selector), 0., 0., cx)?;
                Ok(cx.spawn(async move |_, _| match inspect.await {
                    Some(payload) => {
                        ToolOutput::text(format!(r#"{{"tainted":true,"element":{payload}}}"#))
                    }
                    None => ToolOutput::error("Preview changed or did not respond."),
                }))
            }
            "reload_board" => self.reload_preview(cx),
            _ => Err("Unknown preview tool.".into()),
        }
    }

    fn reload_preview(&mut self, cx: &mut Context<Self>) -> Result<Task<ToolOutput>, String> {
        let live = self.live_board.as_ref().ok_or("No active preview.")?;
        let target = live
            .document
            .preview()
            .cloned()
            .ok_or("No active preview.")?;
        let revision = live.revision;
        let epoch = self.board_epoch;
        let read = cx
            .background_executor()
            .spawn(async move { target.load_document() });
        Ok(cx.spawn(async move |weak, cx| {
            let Ok(doc) = read.await else {
                return ToolOutput::error("Local server unavailable.");
            };
            let updated = weak.update(cx, |ws, cx| {
                let live = ws
                    .live_board
                    .as_ref()
                    .filter(|l| ws.board_epoch == epoch && l.revision == revision)?;
                let chat = live.chat.upgrade()?;
                let wide = chat.read(cx).board_is_wide();
                let session = live.session.upgrade()?;
                let deck = session.read(cx).board_deck();
                let b = deck
                    .current()
                    .filter(|b| deck.is_open() && b.revision() == revision && b.id() == live.id)?;
                let title = b.title().to_string();
                session.update(cx, |s, cx| {
                    s.show_board(live.id.clone(), title, doc, false, wide, cx)
                        .ok()
                })
            });
            match updated {
                Ok(Some(revision)) => {
                    ToolOutput::text(json!({"revision":revision,"status":"loading"}).to_string())
                }
                _ => ToolOutput::error("Preview changed before reload."),
            }
        }))
    }
}
