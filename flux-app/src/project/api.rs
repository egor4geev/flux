//! File tree events, project windows and the tabs of a task context.

/// The enums, one per file.
mod enums {
    pub(super) mod file_tree_event;
    pub(super) mod left_island;
    pub(super) mod right_island;
}
/// The structs, one per file.
mod structs {
    pub(super) mod open_projects;
    pub(super) mod project_state;
    pub(super) mod saved_chat;
    pub(super) mod saved_plugin_tab;
    pub(super) mod saved_tab;
    pub(super) mod saved_window;
    pub(super) mod tabs;
}

pub(crate) use enums::file_tree_event::FileTreeEvent;
pub(crate) use enums::left_island::LeftIsland;
pub(crate) use enums::right_island::RightIsland;
pub(crate) use structs::open_projects::OpenProjects;
pub(crate) use structs::project_state::ProjectState;
pub(crate) use structs::saved_chat::SavedChat;
pub(crate) use structs::saved_plugin_tab::SavedPluginTab;
pub(crate) use structs::saved_tab::SavedTab;
pub(crate) use structs::saved_window::SavedWindow;
pub(crate) use structs::tabs::Tabs;
