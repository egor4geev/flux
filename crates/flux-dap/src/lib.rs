//! Debugging without UI: the breakpoints of a project, the adapters of the languages and, through
//! the Debug Adapter Protocol, sessions with them.
//!
//! Layers:
//! - [`api`] — shared contracts: a [`Breakpoint`], how a language is debugged ([`DebugAdapter`]),
//!   what is asked to be debugged ([`DebugRequest`]) and how it starts ([`DebugLaunch`]), what a
//!   session is told ([`DebugCommand`]) and what it says ([`DebugEvent`]).
//! - `model` — the breakpoints ([`BreakpointStore`]), the adapters Flux knows ([`AdapterRegistry`])
//!   and which of them debugs a configuration ([`adapter_for`]), what is known of a session
//!   ([`DebugState`]).
//! - `services` — what comes before a session ([`prepare`]) and the session ([`DebugSession`]): the
//!   adapter's process, the connections, the commands.
//!
//! Lines and columns are counted from 0 here, as everywhere in Flux; the protocol's are asked for
//! from 1 and translated at the wire.

pub mod api;
mod model {
    pub mod adapters;
    pub mod breakpoints;
    pub mod launching;
    pub mod settings;
    pub mod state;
}

mod services {
    pub mod preparing;
    pub mod session;
    pub mod wire;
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
pub use model::launching::adapter_for;
pub use model::settings::DEBUG_CONFIG_REL_PATH;
pub use model::state::{Console, ConsoleLine, DebugState, VariablePath, VariableRow, Watch};
pub use services::preparing::prepare;
pub use services::session::{DebugSession, Preparing};
