use std::collections::BTreeMap;

/// Security filter applied to [`SessionTools`] when a [`ClaudeSession`] runs for a flow.
///
/// [`SessionTools`]: crate::plugins::tools::SessionTools
/// [`ClaudeSession`]: crate::agents::session::ClaudeSession
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FlowToolFilter {
    /// Whether `write = true` plugin tools may be exposed or called (always `false` in Part 2).
    pub allow_write_tools: bool,
    /// When tainted by foreign text, pin plugin reads to this exact `(plugin_id, origin_target)`.
    pub pinned_origin: Option<(String, String)>,
    /// The targets the flow binds, by plugin (API 0.9): each call of a plugin's tool carries its
    /// plugin's ones (`tools.call-grants`).
    pub grants: BTreeMap<String, Vec<String>>,
    /// A private step's session (API 0.9): how its tool steps look is never kept on disk.
    pub private: bool,
}
