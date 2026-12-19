//! What the Git windows hand the workspace: the store's events, the commit window's requests and the
//! Git window's tabs leaving or arriving.

/// The enums, one per file.
mod enums {
    pub(super) mod commit_panel_event;
    pub(super) mod git_event;
    pub(super) mod git_window_event;
}

pub(crate) use enums::commit_panel_event::CommitPanelEvent;
pub(crate) use enums::git_event::GitEvent;
pub(crate) use enums::git_window_event::GitWindowEvent;
