use std::path::PathBuf;

use gpui::{Subscription, WeakEntity};

use crate::editor::Editor;

/// A document whose gutter shows its breakpoints.
pub(in crate::debug::ui::marks) struct MarkedFile {
    pub(in crate::debug::ui::marks) editor: WeakEntity<Editor>,
    /// The document's file when it was last looked at.
    pub(in crate::debug::ui::marks) path: Option<PathBuf>,
    pub(in crate::debug::ui::marks) _events: [Subscription; 3],
}
