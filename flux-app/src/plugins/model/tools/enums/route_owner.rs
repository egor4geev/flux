use std::sync::mpsc::Sender;

use gpui::WeakEntity;

use crate::agents::session::ClaudeSession;
use crate::plugins::api::FlowToolReply;

pub(in crate::plugins::model::tools) enum RouteOwner {
    Session(WeakEntity<ClaudeSession>),
    Flow {
        auto_confirm: bool,
        reply: Option<Sender<FlowToolReply>>,
    },
}
