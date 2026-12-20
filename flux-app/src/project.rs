//! The project of a window: the file tree, recent projects, the window's saved state, the project popup and task
//! contexts.

/// Events and saved data shared with the rest of the window.
pub(crate) mod api;
/// File tree rows, navigation and transfers, the tabs kept for each task and the commands that switch contexts.
mod model {
    pub(crate) mod file_tree;
    pub(crate) mod task_contexts;
}
/// The file tree and the project popup.
mod ui {
    pub(crate) mod file_tree;
    pub(crate) mod popup;
}
/// File tree operations, recent projects and the state of project windows on disk.
mod services {
    pub(crate) mod file_tree;
    pub(crate) mod recent;
    pub(crate) mod state;
}

pub(crate) use model::task_contexts;
pub(crate) use services::{recent, state};
pub(crate) use ui::popup;

/// The file tree panel, events and actions at the original project path.
pub(crate) mod file_tree {
    pub(crate) use super::ui::file_tree::{
        DraggedEntry, FileTreeEvent, FileTreePanel, ToggleFocus, ToggleOpen, init,
    };
}
