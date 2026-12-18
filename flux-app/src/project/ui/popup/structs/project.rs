use std::path::PathBuf;

use gpui::Hsla;

/// A project as the popup draws it.
#[derive(Debug, Clone)]
pub(in crate::project::ui::popup) struct Project {
    pub(in crate::project::ui::popup) path: PathBuf,
    pub(in crate::project::ui::popup) name: String,
    pub(in crate::project::ui::popup) initials: String,
    pub(in crate::project::ui::popup) hue: Hsla,
    pub(in crate::project::ui::popup) branch: Option<String>,
    pub(in crate::project::ui::popup) current: bool,
    pub(in crate::project::ui::popup) open_elsewhere: bool,
}
