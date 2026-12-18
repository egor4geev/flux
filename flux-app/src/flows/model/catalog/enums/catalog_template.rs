use serde_json::Value;

/// Recipe for instantiating a fresh [`Node`] from a [`CatalogItem`].
///
/// [`Node`]: flux_flow::Node
/// [`CatalogItem`]: crate::flows::model::catalog::CatalogItem
#[derive(Debug, Clone)]
pub(crate) enum CatalogTemplate {
    PluginTrigger {
        plugin_id: String,
        trigger_id: String,
        title: String,
        description: String,
    },
    PluginAction {
        plugin_id: String,
        tool_name: String,
        title: String,
        description: String,
        write: bool,
        target_arg: Option<String>,
        default_arguments: Value,
        draft_field: Option<String>,
    },
    FastAiRouter,
    AgentSession,
    QuotaRouter,
    HumanApproval,
    AntiLoopGuard,
    QuietHoursGuard,
    TimerTrigger,
    NotifyOp,
    ProjectCheckOp,
    GitWorktreeOp,
    RouteProjectGroupOp,
}
