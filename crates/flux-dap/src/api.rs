//! Public contracts of `flux-dap`.

mod enums {
    pub(super) mod adapter_origin;
    pub(super) mod breakpoint_kind;
    pub(super) mod debug_command;
    pub(super) mod debug_error;
    pub(super) mod debug_event;
    pub(super) mod debug_status;
    pub(super) mod evaluate_context;
    pub(super) mod output_kind;
    pub(super) mod scope_kind;
    pub(super) mod start_kind;
    pub(super) mod start_step;
    pub(super) mod step;
    pub(super) mod stop_reason;
    pub(super) mod transport;
}

mod structs {
    pub(super) mod breakpoint;
    pub(super) mod breakpoint_answer;
    pub(super) mod breakpoint_details;
    pub(super) mod breakpoint_id;
    pub(super) mod capabilities;
    pub(super) mod debug_adapter;
    pub(super) mod debug_launch;
    pub(super) mod debug_output;
    pub(super) mod debug_request;
    pub(super) mod debug_thread;
    pub(super) mod evaluation;
    pub(super) mod exception_filter;
    pub(super) mod frame_id;
    pub(super) mod place;
    pub(super) mod scope;
    pub(super) mod stack_frame;
    pub(super) mod stop;
    pub(super) mod thread_id;
    pub(super) mod variable;
    pub(super) mod variables_ref;
}

mod implementations {
    mod breakpoint;
    mod breakpoint_details;
}

pub use enums::adapter_origin::AdapterOrigin;
pub use enums::breakpoint_kind::BreakpointKind;
pub use enums::debug_command::DebugCommand;
pub use enums::debug_error::DebugError;
pub use enums::debug_event::DebugEvent;
pub use enums::debug_status::DebugStatus;
pub use enums::evaluate_context::EvaluateContext;
pub use enums::output_kind::OutputKind;
pub use enums::scope_kind::ScopeKind;
pub use enums::start_kind::StartKind;
pub use enums::start_step::StartStep;
pub use enums::step::Step;
pub use enums::stop_reason::StopReason;
pub use enums::transport::Transport;
pub use structs::breakpoint::Breakpoint;
pub use structs::breakpoint_answer::BreakpointAnswer;
pub use structs::breakpoint_details::BreakpointDetails;
pub use structs::breakpoint_id::BreakpointId;
pub use structs::capabilities::Capabilities;
pub use structs::debug_adapter::DebugAdapter;
pub use structs::debug_launch::DebugLaunch;
pub use structs::debug_output::DebugOutput;
pub use structs::debug_request::DebugRequest;
pub use structs::debug_thread::DebugThread;
pub use structs::evaluation::Evaluation;
pub use structs::exception_filter::ExceptionFilter;
pub use structs::frame_id::FrameId;
pub use structs::place::Place;
pub use structs::scope::Scope;
pub use structs::stack_frame::StackFrame;
pub use structs::stop::Stop;
pub use structs::thread_id::ThreadId;
pub use structs::variable::Variable;
pub use structs::variables_ref::VariablesRef;
