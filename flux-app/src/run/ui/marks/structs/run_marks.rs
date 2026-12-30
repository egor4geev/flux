use std::collections::HashMap;
use std::path::PathBuf;

use gpui::{Entity, EntityId};

use crate::run::RunPanel;
use crate::run::ui::marks::MarkedFile;

/// The marks of the window's documents.
pub(crate) struct RunMarks {
    pub(in crate::run::ui::marks) root: Option<PathBuf>,
    /// Knows how everything that ran has done.
    pub(in crate::run::ui::marks) panel: Entity<RunPanel>,
    /// By their editors.
    pub(in crate::run::ui::marks) files: HashMap<EntityId, MarkedFile>,
}
