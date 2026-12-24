//! The project of a window: the file tree, recent projects, the window's saved state, the project popup and task
//! contexts.

/// The actions with fields.
pub(crate) mod actions;
/// Events and saved data shared with the rest of the window.
pub(crate) mod api;
/// File tree rows, navigation and transfers, and the tabs kept for each task.
mod model {
    pub(crate) mod file_tree;
    pub(crate) mod tab_places;
    pub(crate) mod task_contexts;
}
/// The file tree, the project popup, the task context picker and the commands that switch contexts.
mod ui {
    pub(crate) mod file_tree;
    pub(crate) mod popup;
    pub(crate) mod task_contexts;
}
/// File tree operations, recent projects, the state of project windows and task contexts on disk.
mod services {
    pub(crate) mod file_tree;
    pub(crate) mod recent;
    pub(crate) mod state;
    pub(crate) mod task_contexts;
}

pub(crate) use services::{recent, state};
pub(crate) use ui::popup;

/// The file tree panel, events and actions at the original project path.
pub(crate) mod file_tree {
    pub(crate) use super::ui::file_tree::{
        FileTreeEvent, FileTreePanel, ToggleFocus, ToggleOpen, init,
    };
}

/// Saved tabs and task context commands at the original project path.
pub(crate) mod task_contexts {
    pub(crate) use super::model::task_contexts::{SavedChat, Tabs};
    pub(crate) use super::ui::task_contexts::{
        init, remove_for_plugin, switch_for_plugin, workspace_actions,
    };
}
