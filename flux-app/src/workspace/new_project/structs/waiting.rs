use gpui::{Subscription, WeakEntity};

use crate::project::new_project::{CreatedProject, NewProjectForm};

/// The project that is being opened.
pub(in crate::workspace) struct Waiting {
    pub(in crate::workspace) project: CreatedProject,
    /// The form closes when the project opens.
    pub(in crate::workspace) form: WeakEntity<NewProjectForm>,
    /// Hears of the windows that appear meanwhile.
    pub(in crate::workspace) _windows: Subscription,
}
