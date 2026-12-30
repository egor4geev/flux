//! Debugging without UI: the breakpoints of a project, the adapters of the languages and, through
//! the Debug Adapter Protocol, sessions with them.
//!
//! Layers:
//! - [`api`] — shared contracts: a [`Breakpoint`], how a language is debugged ([`DebugAdapter`]),
//!   what is asked to be debugged ([`DebugRequest`]) and how it starts ([`DebugLaunch`]), what a
//!   session is told ([`DebugCommand`]) and what it says ([`DebugEvent`]).
//! - `model` — the breakpoints ([`BreakpointStore`]) and the adapters Flux knows
//!   ([`AdapterRegistry`]).
//!
//! Lines and columns are counted from 0 here, as everywhere in Flux; the protocol's are asked for
//! from 1 and translated at the wire.

pub mod api;
mod model {
    pub mod adapters;
    pub mod breakpoints;
}

pub use api::{
    AdapterOrigin, Breakpoint, BreakpointAnswer, BreakpointDetails, BreakpointId, BreakpointKind,
    Capabilities, DebugAdapter, DebugCommand, DebugError, DebugEvent, DebugLaunch, DebugOutput,
    DebugRequest, DebugStatus, DebugThread, EvaluateContext, Evaluation, ExceptionFilter, FrameId,
    OutputKind, Place, Scope, ScopeKind, StackFrame, StartKind, StartStep, Step, Stop, StopReason,
    ThreadId, Transport, Variable, VariablesRef,
};
pub use model::adapters::AdapterRegistry;
pub use model::breakpoints::BreakpointStore;
