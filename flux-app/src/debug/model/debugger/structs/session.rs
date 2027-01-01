use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use flux_dap::{
    Breakpoint, DebugAdapter, DebugRequest, DebugSession, DebugState, Evaluation, FrameId,
};
use futures::channel::oneshot::Sender;
use gpui::Task;

use crate::debug::model::debugger::{Awaited, EmptyScopes, Held, Pace};
use crate::run::api::StartedBy;

/// One debugging, from the click to the closed panel.
pub(crate) struct Session {
    /// Of all the sessions of this Flux: what comes from another one isn't for it.
    pub(in crate::debug::model::debugger) number: u64,
    pub(in crate::debug::model::debugger) request: DebugRequest,
    pub(in crate::debug::model::debugger) by: StartedBy,
    /// An agent started it, and the user drives it now: the agent waits until they give it back.
    pub(in crate::debug::model::debugger) taken: bool,
    pub(in crate::debug::model::debugger) adapter: Option<DebugAdapter>,
    pub(in crate::debug::model::debugger) state: DebugState,
    pub(in crate::debug::model::debugger) empty_scopes: EmptyScopes,
    /// None before the files are saved.
    pub(in crate::debug::model::debugger) link: Option<DebugSession>,

    // --- Between two stops ---
    /// What the list and the code show until the next stop has come whole.
    pub(in crate::debug::model::debugger) held: Held,
    pub(in crate::debug::model::debugger) pace: Pace,
    pub(in crate::debug::model::debugger) fading: Option<Task<()>>,
    /// What was asked about the place where the program stands and hasn't been answered.
    pub(in crate::debug::model::debugger) awaited: HashSet<Awaited>,
    /// It was told to go on and hasn't said a word since.
    pub(in crate::debug::model::debugger) told_to_go: Option<Instant>,
    /// The agents that wait for a value, by the number of the request.
    pub(in crate::debug::model::debugger) evaluations:
        HashMap<u64, Sender<Result<Evaluation, String>>>,
    /// The user made it go one step then, and it hasn't stood since.
    pub(in crate::debug::model::debugger) stepped: Option<Instant>,
    /// The user has chosen another call, and it isn't shown yet.
    pub(in crate::debug::model::debugger) chosen: bool,
    /// The frame shown last.
    pub(in crate::debug::model::debugger) frame: Option<FrameId>,

    // --- The console ---
    /// The lines the user has asked with, and those that answer; what the debugger says of itself
    /// looks the same otherwise.
    pub(in crate::debug::model::debugger) asked: HashSet<u64>,
    pub(in crate::debug::model::debugger) answered: HashSet<u64>,

    // --- What it was told ---
    pub(in crate::debug::model::debugger) breakpoints: Vec<Breakpoint>,
    /// The files written since the program was built: they aren't its own any more.
    pub(in crate::debug::model::debugger) saved: HashSet<PathBuf>,
    /// The line to run to, until the next stop.
    pub(in crate::debug::model::debugger) once: Option<Breakpoint>,

    // --- Its end ---
    /// Its adapter has ended and its program with it: the next one waits for this.
    pub(in crate::debug::model::debugger) ended: Arc<AtomicBool>,
    pub(in crate::debug::model::debugger) stopping: bool,
    /// What begins after it.
    pub(in crate::debug::model::debugger) again: Option<(Box<DebugRequest>, StartedBy)>,

    // --- What telemetry counts ---
    /// The program runs since then.
    pub(in crate::debug::model::debugger) launched: Option<Instant>,
    pub(in crate::debug::model::debugger) counted: bool,
    pub(in crate::debug::model::debugger) counting: Option<Task<()>>,
}
