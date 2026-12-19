use gpui::{FocusHandle, WeakEntity};

use crate::project::ui::popup::Project;
use crate::workspace::Workspace;

pub struct ProjectPopup {
    pub(in crate::project::ui::popup) workspace: WeakEntity<Workspace>,
    pub(in crate::project::ui::popup) projects: Vec<Project>,
    /// The highlighted row: a project, or «Open…» after them (`projects.len()`). The pointer
    /// moves it too, as in JetBrains' popups.
    pub(in crate::project::ui::popup) selected: usize,
    pub(in crate::project::ui::popup) focus_handle: FocusHandle,
}
