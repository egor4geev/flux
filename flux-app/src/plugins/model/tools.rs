//! Claude's tools from plugins (API 0.5, FluxGram part 1, wiki ADR-043): the manifest's `[[tools]]`
//! of the plugins running in a window join Flux's MCP server `flux` of each Claude session the
//! window starts (the CLI reads the list once, when its process starts: a plugin turned on later
//! is in the next sessions). Claude sees a tool as `mcp__flux__<prefix>_<name>`, the prefix from
//! the plugin's id (`flux.fluxgram` → `fluxgram`).
//!
//! A call goes to the plugin's instance in the session's window as `tool-called`, under an id of
//! the app's own counter; the plugin's answer (`tools.respond`) goes back to the session: the text
//! for Claude, and how the step looks in the chat ([`StepOutput`]). A `write` tool's card
//! (`tools.confirm`) is a question of the session, as a permission card is — in any permission
//! mode (the session's hook allows Flux's tools; the plugin asks): the chat shows it above the
//! field, the status bar and the notifications count it. An interrupt, a closed session or a
//! stopped plugin ends the call: the plugin hears `tool-cancelled`, Claude gets an error. A plugin
//! that doesn't answer keeps the call running until Claude is stopped (reading a long history
//! takes its time).
//!
//! How the answered steps look is kept across restarts too ([`kept`]: a file next to the open
//! sessions', the newest [`KEPT_STEPS`] steps): a resumed session shows the same step lines.
//!
//! [`kept`]: crate::plugins::model::tools::implementations::session_tools::kept
//! [`KEPT_STEPS`]: crate::plugins::model::tools::implementations::session_tools::KEPT_STEPS

/// The enums, one per file.
mod enums {
    pub(super) mod confirm_decision;
    pub(super) mod route_owner;
    pub(super) mod route_target;
}
/// The structs, one per file.
mod structs {
    pub(super) mod calls;
    pub(super) mod card_shown;
    pub(super) mod pending_call;
    pub(super) mod route;
    pub(super) mod session_tools;
    pub(super) mod step_output;
    pub(super) mod tool_source;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod calls;
    pub(super) mod flow_calls;
    pub(super) mod responses;
    pub(super) mod routing;
    pub(super) mod session_tools;
    mod step_output;
    pub(super) mod tool_list;
}

pub(crate) use crate::plugins::api::{CallEnd, FlowToolFilter, FlowToolReply, PluginTool};
use enums::confirm_decision::ConfirmDecision;
use enums::route_owner::RouteOwner;
use enums::route_target::RouteTarget;
pub(crate) use implementations::flow_calls::{cancel_flow_call, start_flow_call, window_running};
use implementations::flow_calls::{check_filter, runs_plugin};
pub(crate) use implementations::responses::{
    confirm, confirm_from_service, respond, respond_from_service, service_stopped,
    store_plugin_stopped,
};
use implementations::routing::{forget_route, next_id, route_target, send_target};
pub(crate) use implementations::tool_list::group_title;
use implementations::tool_list::list;
use structs::calls::Calls;
pub(crate) use structs::card_shown::CardShown;
use structs::pending_call::PendingCall;
use structs::route::Route;
pub(crate) use structs::session_tools::SessionTools;
pub(crate) use structs::step_output::StepOutput;
use structs::tool_source::ToolSource;
