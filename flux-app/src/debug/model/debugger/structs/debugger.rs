use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_dap::{BreakpointAnswer, BreakpointId, BreakpointStore};
use gpui::EntityId;

use crate::debug::model::debugger::{Adapters, Session};

/// Debugging in a window.
#[derive(Default)]
pub(crate) struct Debugger {
    pub(in crate::debug::model::debugger) breakpoints: BreakpointStore,
    /// The breakpoints the agents set, by the session of each: the others are the user's.
    pub(in crate::debug::model::debugger) owners: HashMap<BreakpointId, EntityId>,
    /// What the debugger said of them, while something is debugged.
    pub(in crate::debug::model::debugger) answers: HashMap<BreakpointId, BreakpointAnswer>,
    /// Edits nobody has saved moved these: where they stand in the file the program was built from.
    pub(in crate::debug::model::debugger) on_disk: HashMap<BreakpointId, usize>,
    pub(in crate::debug::model::debugger) adapters: Adapters,
    /// What is debugged, or was until its panel is closed.
    pub(in crate::debug::model::debugger) session: Option<Session>,
    /// The sessions let go of whose adapters may be ending still.
    pub(in crate::debug::model::debugger) leaving: Vec<Arc<AtomicBool>>,
    pub(in crate::debug::model::debugger) watches: Vec<String>,
    /// The exceptions to stop at, by the ids of the adapters.
    pub(in crate::debug::model::debugger) exceptions: BTreeMap<String, Vec<String>>,
}
