//! The project of a window: the file tree, recent projects, a new project, the window's saved state, the project popup
//! and task contexts.

/// The actions with fields.
pub(crate) mod actions;
/// Events and saved data shared with the rest of the window.
pub(crate) mod api;
/// File tree rows, navigation and transfers, the presets of a new project and the tabs kept for each task.
mod model {
    pub(crate) mod file_tree;
    pub(crate) mod new_project;
    pub(crate) mod tab_places;
    pub(crate) mod task_contexts;
}
/// The file tree, the form of a new project, the project popup, the task context picker and the commands that switch
/// contexts.
mod ui {
    pub(crate) mod file_tree;
    pub(crate) mod new_project;
    pub(crate) mod popup;
    pub(crate) mod task_contexts;
}
/// File tree operations, the files of a new project, recent projects, the state of project windows and task contexts on
/// disk.
mod services {
    pub(crate) mod file_tree;
    pub(crate) mod new_project;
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

/// The form of a new project.
pub(crate) mod new_project {
    pub(crate) use super::ui::new_project::{CreatedProject, FirstTask, NewProjectForm};
}

/// Saved tabs and task context commands at the original project path.
pub(crate) mod task_contexts {
    pub(crate) use super::model::task_contexts::{SavedChat, Tabs};
    pub(crate) use super::ui::task_contexts::{
        init, remove_for_plugin, switch_for_plugin, workspace_actions,
    };
}
