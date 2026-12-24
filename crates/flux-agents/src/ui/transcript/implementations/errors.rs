//! A request that failed, in the conversation: why, and what to do about it.

use std::time::SystemTime;

use flux_agent::{EntryId, EntryKind, Notice};
use gpui::prelude::*;
use gpui::{AnyElement, SharedString, div, px};

use crate::model::console::{resets_at, seconds};
use crate::model::transcript::lost_connection;
use crate::ui::blocks::{AnswerLook, answer_button, answer_with};
use crate::ui::transcript::{Renderer, callout_box};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};

impl Renderer<'_> {
    pub(in crate::ui::transcript) fn error(
        &self,
        id: EntryId,
        kind: &str,
        text: &str,
    ) -> AnyElement {
        let agent = self.descriptor.name.as_str();
        let signs_in = matches!(kind, "authentication_failed" | "oauth_org_not_allowed");
        let title = match kind {
            _ if signs_in => trf("{0} needs you to sign in again", &[&agent]),
            "rate_limit" => self.limit_title(id),
            "billing_error" => tr("A billing problem stopped the request").into(),
            "overloaded" => trf("{0} is overloaded — try again in a moment", &[&agent]),
            "max_output_tokens" => tr("The answer hit the output limit").into(),
            _ if lost_connection(text) => trf("No connection to {0}", &[&agent]),
            _ => tr("The request failed").into(),
        };
        let body = (!text.is_empty()).then(|| SharedString::from(text.to_string()));
        self.failure(id, title, body, None, signs_in)
    }

    /// The limit is used up; the failure the agent stopped at says until when.
    fn limit_title(&self, id: EntryId) -> String {
        let reached = tr("Usage limit reached");
        match self.limit_reset.filter(|_| self.can_retry(id)) {
            Some(at) => {
                let now = seconds(SystemTime::now());
                format!("{reached} · {}", resets_at(now, seconds(at)))
            }
            None => reached.into(),
        }
    }

    /// The agent's process stopped, or didn't start.
    pub(in crate::ui::transcript) fn exited(
        &self,
        id: EntryId,
        code: Option<i32>,
        stderr: &[String],
    ) -> AnyElement {
        let agent = self.descriptor.name.as_str();
        let title = match code {
            Some(code) => trf("{0} stopped (exit code {1})", &[&agent, &code]),
            None => trf("{0} couldn't start", &[&agent]),
        };
        let body = tr("Send a message to start it again.").into();
        let details = (!stderr.is_empty()).then(|| stderr.join("\n"));
        self.failure(id, title, Some(body), details, false)
    }

    fn failure(
        &self,
        id: EntryId,
        title: String,
        body: Option<SharedString>,
        details: Option<String>,
        signs_in: bool,
    ) -> AnyElement {
        let ui = self.ui;
        let retry = self.can_retry(id).then(|| {
            let chat = self.chat.clone();
            let mark = icon(IconName::Refresh, ui.text_muted).size(px(13.));
            answer_with(
                ("claude-retry", id),
                Some(mark.into_any_element()),
                tr("Retry"),
                AnswerLook::Plain,
                ui,
            )
            .on_click(move |_, _, cx| {
                chat.update(cx, |chat, cx| chat.retry_last_message(cx)).ok();
            })
        });
        let sign_in = signs_in.then(|| {
            let look = AnswerLook::Quiet;
            answer_button(("claude-sign-in", id), tr("Sign In"), look, ui)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(crate::SignIn), cx))
        });
        let actions = (retry.is_some() || sign_in.is_some()).then(|| {
            div()
                .w_full()
                .min_w_0()
                .flex()
                .gap(px(6.))
                .children(retry)
                .children(sign_in)
                .into_any_element()
        });
        callout_box(
            icon(IconName::Error, ui.error)
                .size(px(14.))
                .into_any_element(),
            title,
            body,
            details,
            ui.error,
            actions,
            ui,
        )
    }

    /// The failure is the last thing that happened, the agent does nothing, and there is a message
    /// to send again.
    fn can_retry(&self, id: EntryId) -> bool {
        let after_it = |kind: &EntryKind| {
            matches!(
                kind,
                EntryKind::User(_)
                    | EntryKind::Text { .. }
                    | EntryKind::Tool(_)
                    | EntryKind::Notice(Notice::Error { .. } | Notice::Exited { .. })
            )
        };
        !self.agent
            && !self.model.status.is_working()
            && self.model.pending.is_empty()
            && self
                .model
                .entries
                .iter()
                .rev()
                .find(|entry| after_it(&entry.kind))
                .is_some_and(|entry| entry.id == id)
    }
}
