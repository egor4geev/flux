//! Optional, off-thread prompt analysis. Never delays sending a message.

use std::time::Duration;

use flux_base::i18n::tr;
use gpui::Context;

use crate::model::prompt_intelligence::eligible;
use crate::services::local_embeddings::{auto_enabled, improve};
use crate::ui::composer::Composer;

impl Composer {
    pub(in crate::ui::composer) fn analyze_draft(&mut self, cx: &mut Context<Self>) {
        self.prompt_analysis_task = None;
        self.prompt_analysis = None;
        if !auto_enabled()
            || self.shell_mode
            || self.agent.is_some()
            || self.editing.is_some()
            || self.reply.is_some()
            || !self.board_annotations.is_empty()
            || !self.images.is_empty()
            || !self.attachments.is_empty()
        {
            return;
        }
        let draft = self.input.read(cx).text();
        let prompt = draft.trim().to_owned();
        if !eligible(&prompt) {
            return;
        }
        self.prompt_analysis_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(550))
                .await;
            let worker_prompt = prompt.clone();
            let result = cx
                .background_executor()
                .spawn(async move { improve(&worker_prompt) })
                .await;
            this.update(cx, |this, cx| {
                if this.input.read(cx).text() == draft {
                    this.prompt_analysis = result.map(|enhanced| (prompt, enhanced));
                    cx.notify();
                }
            }).ok();
        }));
    }

    pub(in crate::ui::composer) fn enhance_message(
        &self,
        message: &mut String,
        prompt: &str,
    ) -> String {
        let written = message.clone();
        if let Some(approach) = self.cached_enhancement(prompt) {
            message.push_str(approach);
        }
        written
    }

    fn cached_enhancement(&self, prompt: &str) -> Option<&str> {
        if !auto_enabled()
            || self.shell_mode
            || self.agent.is_some()
            || self.editing.is_some()
            || self.reply.is_some()
            || !self.board_annotations.is_empty()
            || !self.images.is_empty()
            || !self.attachments.is_empty()
        {
            return None;
        }
        let (original, enhanced) = self.prompt_analysis.as_ref()?;
        if original != prompt {
            return None;
        }
        enhanced.strip_prefix(prompt)
    }

    /// /enhance never sends a message. It replaces the command with an editable preview;
    /// the user must send that preview explicitly. If the worker fails, restore its input.
    pub(in crate::ui::composer) fn preview_enhancement(
        &mut self,
        body: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(rest) = body.strip_prefix("/enhance") else {
            return false;
        };
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return false;
        }
        let prompt = rest.trim().to_owned();
        if prompt.is_empty() {
            self.notice = Some(tr("Enter a prompt after /enhance").into());
            cx.notify();
            return true;
        }
        let expected = self.input.read(cx).text();
        self.prompt_analysis_task = Some(cx.spawn(async move |this, cx| {
            let worker_prompt = prompt.clone();
            let result = cx
                .background_executor()
                .spawn(async move { improve(&worker_prompt) })
                .await;
            this.update(cx, |this, cx| {
                if this.input.read(cx).text() != expected {
                    return;
                }
                let failed = result.is_none();
                let preview = result.unwrap_or(prompt);
                this.input.update(cx, |input, cx| input.set_text(&preview, cx));
                this.close_suggestions(cx);
                if failed {
                    this.notice = Some(tr("Local enhancement unavailable; original prompt preserved").into());
                }
                cx.notify();
            }).ok();
        }));
        true
    }
}
