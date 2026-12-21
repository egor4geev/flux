use std::sync::mpsc::Sender;

use gpui::WeakEntity;

use crate::agents::session::AgentSession;
use crate::api::FlowToolReply;

pub(in crate::model::tools) enum RouteOwner {
    Session(WeakEntity<AgentSession>),
    Flow {
        auto_confirm: bool,
        reply: Option<Sender<FlowToolReply>>,
    },
}
