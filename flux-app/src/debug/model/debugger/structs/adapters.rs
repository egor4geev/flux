use std::path::PathBuf;

use flux_dap::AdapterRegistry;
use gpui::Task;

/// The debuggers the window's project can have.
#[derive(Default)]
pub(in crate::debug::model::debugger) struct Adapters {
    pub(in crate::debug::model::debugger) root: Option<PathBuf>,
    /// Flux's own, the plugins', the project's.
    pub(in crate::debug::model::debugger) known: AdapterRegistry,
    /// Why the project's own can't be read; the others are there all the same.
    pub(in crate::debug::model::debugger) error: Option<String>,
    pub(in crate::debug::model::debugger) reading: Option<Task<()>>,
}
