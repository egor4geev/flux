//! The stable ids of the tools on the strips and of the status bar's items, with their defaults.

use crate::model::settings::{StatusItem, ToolSpec, ToolZone};

/// Flux's own tools in their default order. The ones hidden by default are a click away in the "…"
/// menu, and in the command palette.
pub const TOOLS: &[ToolSpec] = &[
    tool("agents", ToolZone::LeftTop),
    tool("project", ToolZone::LeftTop),
    tool("search", ToolZone::LeftTop),
    tool("commit", ToolZone::LeftTop),
    tool("boards", ToolZone::LeftTop),
    tool("flows", ToolZone::LeftTop),
    tool("run", ToolZone::LeftTop),
    tool("debug", ToolZone::LeftTop),
    tool("terminal", ToolZone::Hidden),
    tool("git", ToolZone::Hidden),
    tool("problems", ToolZone::Hidden),
    // The bell of the status bar and the gear of the title bar open them already.
    tool("notifications", ToolZone::Hidden),
    tool("settings", ToolZone::Hidden),
];

/// The status bar's own items, left to right.
const STATUS_ITEMS: &[StatusItem] = &[
    // The title bar shows the branch.
    item("branch", false),
    item("problems", true),
    item("server", true),
    item("debug", true),
    item("region", true),
    item("agents", true),
    item("limits", true),
    item("memory", true),
    item("position", true),
    item("indent", true),
    item("encoding", true),
    item("line_ending", false),
    item("language", true),
    // The status in Flux of whoever has confirmed one.
    item("membership", true),
    item("notifications", true),
];

const fn tool(id: &'static str, zone: ToolZone) -> ToolSpec {
    ToolSpec { id, zone }
}

const fn item(id: &'static str, shown: bool) -> StatusItem {
    StatusItem { id, shown }
}

/// The id of a plugin's window on the strips.
pub fn plugin_tool_id(plugin: &str, window: &str) -> String {
    format!("plugin:{plugin}/{window}")
}

/// The status bar's own items, left to right, and which of them a new profile shows.
pub fn status_items() -> &'static [StatusItem] {
    STATUS_ITEMS
}
