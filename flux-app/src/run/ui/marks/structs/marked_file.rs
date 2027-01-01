use std::path::PathBuf;

use flux_run::FileTargets;
use gpui::{Subscription, Task, WeakEntity};

use crate::editor::Editor;

/// A document with what can be run in it.
pub(in crate::run::ui::marks) struct MarkedFile {
    pub(in crate::run::ui::marks) editor: WeakEntity<Editor>,
    /// The document's file when it was looked through last.
    pub(in crate::run::ui::marks) path: Option<PathBuf>,
    /// The editor's marks stand for `targets.targets`, in the same order.
    pub(in crate::run::ui::marks) targets: FileTargets,
    pub(in crate::run::ui::marks) looking: Option<Task<()>>,
    pub(in crate::run::ui::marks) _events: [Subscription; 3],
}
