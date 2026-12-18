use std::time::Duration;

use flux_platform::memory::ProcessMemory;
use flux_plugin::memory::PluginMemory;

#[cfg(doc)]
use crate::app::services::memory_report::report::build;
use crate::app::services::memory_report::report::{AppFacts, ChildGroup, GrammarLine, HeapFacts};

/// The whole report.
#[derive(Debug, Clone, Default)]
pub struct MemoryReport {
    pub facts: AppFacts,
    pub uptime: Option<Duration>,
    /// `None` on a system Flux doesn't count memory on.
    pub process: Option<ProcessMemory>,
    /// The largest first; the programs nobody known started last.
    pub children: Vec<ChildGroup>,
    pub plugins: Vec<PluginMemory>,
    /// Every live store of the grammars (a layers' store holding several languages counts once).
    pub stores: usize,
    pub grammars: Vec<GrammarLine>,
    /// `None` on a system Flux doesn't count the heap on.
    pub heap: Option<HeapFacts>,
    /// How long [`build`] took.
    pub took: Duration,
}
