use super::super::structs::breakpoint_answer::BreakpointAnswer;
use super::super::structs::breakpoint_id::BreakpointId;
use super::super::structs::capabilities::Capabilities;
use super::super::structs::debug_output::DebugOutput;
use super::super::structs::debug_thread::DebugThread;
use super::super::structs::evaluation::Evaluation;
use super::super::structs::frame_id::FrameId;
use super::super::structs::scope::Scope;
use super::super::structs::stack_frame::StackFrame;
use super::super::structs::thread_id::ThreadId;
use super::super::structs::variable::Variable;
use super::super::structs::variables_ref::VariablesRef;
use super::debug_status::DebugStatus;

/// What happens in a session, in the order it happens.
#[derive(Clone, Debug, PartialEq)]
pub enum DebugEvent {
    /// Nothing follows [`DebugStatus::Ended`] and [`DebugStatus::Failed`].
    Status(DebugStatus),
    /// Before the program runs.
    Capabilities(Capabilities),
    /// Once more when the breakpoint finds its place later.
    Breakpoint {
        id: BreakpointId,
        answer: BreakpointAnswer,
    },
    /// All the threads there are, when anything about them changes.
    Threads(Vec<DebugThread>),
    /// The stack of a standing thread, from its frame `from` on. The first part comes by itself,
    /// together with the stop. `total` — how many frames there are, when it is known.
    Frames {
        thread: ThreadId,
        from: usize,
        frames: Vec<StackFrame>,
        total: Option<usize>,
    },
    Scopes {
        frame: FrameId,
        scopes: Vec<Scope>,
    },
    /// `page` — as it was asked for.
    Variables {
        of: VariablesRef,
        page: Option<(usize, usize)>,
        variables: Result<Vec<Variable>, String>,
    },
    Evaluated {
        request: u64,
        result: Result<Evaluation, String>,
    },
    Output(DebugOutput),
}
