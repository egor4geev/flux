use flux_plugin::api::tools::ToolOutput as PluginOutput;

/// Reply sent back to `flux-flow` when a direct `PluginAction` tool call finishes.
#[derive(Clone, Debug)]
pub(crate) struct FlowToolReply {
    pub output: PluginOutput,
    pub contains_foreign_text: bool,
}
