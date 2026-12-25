//! The wait for a created project to get its window.

use std::path::PathBuf;

use gpui::{App, BorrowAppContext, Entity};

use crate::project::new_project::NewProjectForm;
use crate::workspace::new_project::Opening;

/// The folder of the project that waits, as the windows know it.
pub(in crate::workspace::new_project) fn waiting_root(cx: &App) -> Option<PathBuf> {
    let waiting = cx.try_global::<Opening>()?.0.as_ref()?;
    flux_platform::path_style::canonicalize(&waiting.project.root).ok()
}

/// `form` is put away: its project isn't waited for any more.
pub(in crate::workspace::new_project) fn stop_waiting(form: &Entity<NewProjectForm>, cx: &mut App) {
    if cx.has_global::<Opening>() {
        cx.update_global(|opening: &mut Opening, _| {
            opening
                .0
                .take_if(|waiting| waiting.form == form.downgrade());
        });
    }
}
