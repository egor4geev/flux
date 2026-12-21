use crate::plugins::ToolKey;

/// A tool window of the island on the right: Notifications or a plugin's window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RightTool {
    Plugin(ToolKey),
}
