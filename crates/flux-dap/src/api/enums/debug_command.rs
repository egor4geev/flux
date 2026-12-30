use super::super::structs::breakpoint::Breakpoint;
use super::super::structs::frame_id::FrameId;
use super::super::structs::thread_id::ThreadId;
use super::super::structs::variables_ref::VariablesRef;
use super::evaluate_context::EvaluateContext;
use super::step::Step;

/// What a session is told. The answers are among its events
/// ([`DebugEvent`](super::debug_event::DebugEvent)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebugCommand {
    Continue(ThreadId),
    Pause(ThreadId),
    Step(ThreadId, Step),
    /// The breakpoints of the project from now on: those that are off aren't among them.
    Breakpoints(Vec<Breakpoint>),
    /// The exceptions to stop at, by the ids of their filters.
    Exceptions(Vec<String>),
    /// More of a stack, from this frame on.
    Frames {
        thread: ThreadId,
        from: usize,
    },
    Scopes(FrameId),
    /// `page` — of the parts that go by their number: from this one, so many.
    Variables {
        of: VariablesRef,
        page: Option<(usize, usize)>,
    },
    Evaluate {
        /// The answer has it too.
        request: u64,
        expression: String,
        frame: Option<FrameId>,
        context: EvaluateContext,
    },
    /// Ends the program and the adapter: politely, then at once.
    Stop,
}
