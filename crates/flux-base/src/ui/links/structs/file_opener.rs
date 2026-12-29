use std::path::PathBuf;

use gpui::{App, Window};

/// Opens a local file link in the active window's editor without depending on its root view.
pub(in crate::ui::links) struct FileOpener(
    pub(in crate::ui::links) fn(PathBuf, Option<usize>, &mut Window, &mut App),
);
