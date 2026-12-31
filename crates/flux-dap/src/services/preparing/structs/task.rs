use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use flux_run::{RunSpec, TestRunner};

use crate::api::{Breakpoint, DebugAdapter, DebugRequest};
use crate::services::session::Preparing;

/// What is asked to be debugged, on its way to the adapter.
pub(in crate::services::preparing) struct Task<'a> {
    pub(in crate::services::preparing) preparing: &'a Preparing,
    pub(in crate::services::preparing) adapter: &'a DebugAdapter,
    pub(in crate::services::preparing) request: &'a DebugRequest,
    pub(in crate::services::preparing) breakpoints: &'a [Breakpoint],
    /// The command, for the chosen tests only when some are chosen. Its folder is the real one, as
    /// the project's: compilers and adapters know files by their real paths.
    pub(in crate::services::preparing) spec: RunSpec,
    pub(in crate::services::preparing) root: PathBuf,
    /// The runner of the command's tests and where its keys go.
    pub(in crate::services::preparing) tests: Option<(TestRunner, usize)>,
    /// The variables of the user's shell, those of the command over them.
    pub(in crate::services::preparing) shell: BTreeMap<String, String>,
    /// What goes before the command has been run.
    pub(in crate::services::preparing) prepared: Cell<bool>,
}
