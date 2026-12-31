use std::collections::HashMap;

use gpui::{Entity, EntityId};

use crate::debug::Debugger;
use crate::debug::ui::marks::MarkedFile;

/// The breakpoints of the window's documents.
pub(crate) struct BreakpointMarks {
    pub(in crate::debug::ui::marks) debugger: Entity<Debugger>,
    /// By their editors.
    pub(in crate::debug::ui::marks) files: HashMap<EntityId, MarkedFile>,
}
