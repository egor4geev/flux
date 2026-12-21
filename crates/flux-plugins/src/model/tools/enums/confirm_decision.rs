use flux_plugin::api::tools::ConfirmChoice;
use gpui::WeakEntity;

use crate::agents::session::ClaudeSession;

pub(in crate::model::tools) enum ConfirmDecision {
    Missing,
    ReplyNow(ConfirmChoice, &'static str),
    ShowCard(WeakEntity<ClaudeSession>),
}
