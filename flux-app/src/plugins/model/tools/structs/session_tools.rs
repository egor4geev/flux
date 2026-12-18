use std::cell::RefCell;
use std::collections::HashMap;

use gpui::WeakEntity;

use crate::plugins::PluginStore;
use crate::plugins::api::{FlowToolFilter, PluginTool};
use crate::plugins::model::tools::{PendingCall, StepOutput};

/// A session's side of the plugins' tools: the window's plugins, the tools its server lists, the
/// calls in progress and how the answered ones look.
#[derive(Default)]
pub(crate) struct SessionTools {
    pub(in crate::plugins::model::tools) store: Option<WeakEntity<PluginStore>>,
    pub(in crate::plugins::model::tools) flow_filter: Option<FlowToolFilter>,
    pub(in crate::plugins::model::tools) tools: Vec<PluginTool>,
    pub(in crate::plugins::model::tools) calls: HashMap<u64, PendingCall>,
    /// By the step's tool use id.
    pub(in crate::plugins::model::tools) steps: HashMap<String, StepOutput>,
    /// The steps of earlier runs (a resumed session), by tool use id, read from [`kept`](crate::plugins::model::tools::implementations::session_tools::kept) when
    /// first drawn; none — not kept.
    pub(in crate::plugins::model::tools) restored: RefCell<HashMap<String, Option<StepOutput>>>,
}
