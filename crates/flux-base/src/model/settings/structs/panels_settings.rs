use std::collections::BTreeMap;

use crate::model::settings::{FirstPanel, ToolLayout};

/// The panels, the strips and the status bar of a project's window (`panels`, release 0.10.0).
#[derive(Debug, Clone, PartialEq)]
pub struct PanelsSettings {
    /// What a project opens with.
    pub first: FirstPanel,
    /// The console of agents (the chats and their folders) opens on the left beside the chat, when
    /// a project starts with agents.
    pub console: bool,
    /// The button in the title bar that hides the side panel and brings it back.
    pub title_button: bool,
    /// The strips with the tools' buttons at the window's sides.
    pub strips: bool,
    /// The bar at the window's bottom.
    pub status_bar: bool,
    /// The folders of the open file, above its text.
    pub breadcrumbs: bool,
    /// Where the buttons of the tools stand.
    pub tools: ToolLayout,
    /// The status bar's items the user turned on or off, by their stable ids; the rest are as
    /// [`status_items`](crate::model::settings::status_items) has them. An id Flux doesn't know (a
    /// plugin's, a newer Flux's) is kept.
    pub status: BTreeMap<String, bool>,
}
