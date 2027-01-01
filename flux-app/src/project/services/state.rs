//! The state of a project's window between launches (part 10.1), kept per project as JetBrains IDEs
//! keep theirs: the documents open in tabs (in order, the active one, the caret and the scroll of
//! each) and the tabs of plugins' windows with tabs (API 0.5), what the left island shows (the tree,
//! the commit window, the console, a plugin's window), the terminal panel, the tool window on the
//! right (Notifications), and the window's frame. Next to them — which project
//! windows are open (Settings → System Settings → "Reopen projects on startup").
//!
//! Kept in `~/Library/Application Support/flux/projects.json` (`FLUX_PROJECTS_FILE` — another
//! file; in scenarios without it — neither read nor written). A window writes only its project's
//! entry: the file is read, changed and written back through a temporary file and a `rename`, so
//! two Flux processes don't erase each other's projects, and keys this version doesn't know stay.
//! The chats of a project are kept apart, in `claude-sessions.json` ([`crate::agents::history`]).

/// The enums, one per file.
mod enums {
    pub(super) mod window_mode;
}
/// The structs, one per file.
mod structs {
    pub(super) mod saved_bounds;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    mod debug;
    mod saved_bounds;
    pub(super) mod storage;
}

pub(crate) use crate::project::api::{
    LeftIsland, OpenProjects, ProjectState, RightIsland, SavedChatPlace, SavedDiff, SavedPluginTab,
    SavedTab, SavedWindow, TabArea,
};
pub(crate) use enums::window_mode::WindowMode;
pub(crate) use implementations::storage::load;
pub(crate) use implementations::storage::open_projects;
pub(crate) use implementations::storage::save;
pub(crate) use implementations::storage::set_open_projects;
pub(crate) use structs::saved_bounds::SavedBounds;
