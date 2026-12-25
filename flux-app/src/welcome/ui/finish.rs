//! "All set" (the guide's last slide): Open Folder…, a new project, the start page, and the recent projects —
//! Flux's own and those other IDEs on this Mac remember, so the first project is a click away.
//!
//! Other IDEs keep their recent projects in their settings folders under
//! `~/Library/Application Support`: the IDEs of one family in `<IDE><version>/options/
//! recentProjects.xml` (paths with `$USER_HOME$`, the times they were opened), the editors of
//! another in `User/globalStorage/storage.json` (the folders of their Open Recent menu, newest
//! first). Only folders that still exist count; the slide names no IDE. `FLUX_OTHER_IDES_DIR`
//! reads another folder instead (a scenario without it reads none, as it doesn't read Flux's own
//! recent projects).

/// The structs, one per file.
mod structs {
    pub(super) mod offered_projects;
}
/// The code: loading the offered projects, the slide, opening a project, reading the recent
/// projects of Flux and other IDEs.
mod implementations {
    mod offered_projects;
    pub(super) mod project_opening;
    pub(super) mod recent_projects;
    pub(super) mod slide;
}

pub use implementations::project_opening::open_folder;
use implementations::project_opening::{new_project, open_project, start_screen};
use implementations::recent_projects::recent_projects;
pub use implementations::slide::render;
pub use structs::offered_projects::Finish;
