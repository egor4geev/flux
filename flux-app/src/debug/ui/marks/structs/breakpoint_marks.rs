use std::collections::HashMap;

use flux_dap::AdapterRegistry;
use gpui::{Entity, EntityId};

use crate::debug::Debugger;
use crate::debug::ui::marks::MarkedFile;

/// The breakpoints of the window's documents.
pub(crate) struct BreakpointMarks {
    pub(in crate::debug::ui::marks) debugger: Entity<Debugger>,
    /// Knows which files can be debugged.
    pub(in crate::debug::ui::marks) adapters: AdapterRegistry,
    /// By their editors.
    pub(in crate::debug::ui::marks) files: HashMap<EntityId, MarkedFile>,
}
