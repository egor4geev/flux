//! The memory report (release 0.9.0): how much memory Flux takes, what it is made of, and who
//! holds it — the programs Flux started, the plugins, the grammars. Testers send it instead of
//! guesses; it measures the memory work of 0.9.0.
//!
//! Two steps, so that the UI thread only reads what it has at hand: [`app_facts`] on the UI thread
//! (the windows, the processes Flux knows the owners of, the tabs' trees), then [`build`] on a
//! background thread (the system's calls: the process's memory and its regions, the process list,
//! each child's memory). [`report`](fn@report) does both. Nothing runs while nobody asks.

mod plugins;
mod report;

pub use plugins::plugin_label;
use report::megabytes;
pub use report::{
    ChildGroup, GrammarLine, MemoryReport, OwnerKind, graphics_detail, graphics_lines,
    image_cache_name, kind_name, purpose_name, report,
};
#[cfg(doc)]
pub use report::{app_facts, build};
