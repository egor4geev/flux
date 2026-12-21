use flux_agent::session::{AgentSender, UserEntry};
use gpui::prelude::*;
use gpui::{AnyElement, Hsla, div, px};

use crate::model::transcript::time_label;
use crate::ui::transcript::Renderer;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme;

impl Renderer<'_> {
    /// Mailbox entries are prompts to the agent, but their labels and tone distinguish
    /// them from the user's editable messages.
    pub(in crate::ui::transcript) fn message_style(
        &self,
        user: &UserEntry,
    ) -> (Option<AnyElement>, Hsla, Option<String>) {
        let status = match (user.cancelled, user.queued) {
            (true, _) => Some(tr("Cancelled").to_owned()),
            (_, true) => Some(tr("Queued").to_owned()),
            _ => user.at.map(time_label),
        };
        let (caption, tone) = match &user.sender {
            Some(AgentSender::Parent(name)) if name.trim().is_empty() => {
                (tr("From parent agent").to_owned(), self.ui.violet)
            }
            Some(AgentSender::Subagent(name)) if name.trim().is_empty() => {
                (tr("Reply from a subagent").to_owned(), self.ui.success)
            }
            Some(AgentSender::Parent(name)) => (
                trf("From parent agent · {0}", &[&name.trim()]),
                self.ui.violet,
            ),
            Some(AgentSender::Subagent(name)) => {
                (trf("Reply from {0}", &[&name.trim()]), self.ui.success)
            }
            None => return (None, self.ui.accent, status),
        };
        let label = div()
            .max_w_full()
            .flex()
            .gap_1()
            .items_center()
            .text_size(px(theme::TEXT_SM))
            .text_color(self.ui.text_muted)
            .child(icon(IconName::Agent, tone).size(px(14.)).flex_none())
            .child(div().min_w_0().truncate().child(caption))
            .into_any_element();
        (Some(label), tone, status)
    }
}
