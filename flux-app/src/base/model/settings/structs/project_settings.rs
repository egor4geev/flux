use crate::base::model::settings::OpenProjectIn;

/// Settings → System → Projects (part 10.1), as JetBrains IDEs have them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectSettings {
    /// Where a project opens when the window already has one (`projects.open_in`).
    pub open_in: OpenProjectIn,
    /// Flux started without a project (from the Dock, the Finder) opens the projects that were
    /// open when it quit (`projects.reopen`).
    pub reopen: bool,
}
