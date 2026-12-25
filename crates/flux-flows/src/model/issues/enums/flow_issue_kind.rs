/// What is wrong with a flow or with one of its blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FlowIssueKind {
    NoTrigger,
    NotConnected,
    /// The block's plugin is off or not installed; its name.
    PluginOff(String),
    BadCron,
    BadInterval,
    NoPrompt,
    NoWorktreeAbove,
    NoAgents,
    NoCommand,
    NoProjectGroup,
    /// A required field of a plugin's action is empty; the field's name.
    EmptyField(String),
    NoApprovalAbove,
}
