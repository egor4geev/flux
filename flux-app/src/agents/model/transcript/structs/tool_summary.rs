use gpui::SharedString;

use crate::base::icons::IconName;

/// What a tool row says: the icon, the title, the detail (a path, a command…), a note at the end
/// ("+4 −1"), and the line to open the file at.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ToolSummary {
    pub icon: IconName,
    pub title: SharedString,
    pub detail: String,
    /// The detail is code (a command, a pattern).
    pub code: bool,
    pub meta: Option<String>,
    /// Zero-based.
    pub line: Option<usize>,
}
