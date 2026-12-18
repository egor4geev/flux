//! The wire format of `claude` in host mode (`-p --input-format stream-json --output-format
//! stream-json --permission-prompt-tool stdio`): one JSON object per line in both directions.
//!
//! Parsing is tolerant, as the CLI adds frame types and fields between versions: a frame of an
//! unknown type is [`Incoming::Unknown`], a `system` frame of an unknown subtype is
//! [`System::Other`], unknown fields are ignored. Frames Flux writes are built by the functions at
//! the end of the module.

/// The enums, one per file.
mod enums {
    pub(super) mod block;
    pub(super) mod block_start;
    pub(super) mod cli_request;
    pub(super) mod host_request;
    pub(super) mod lifecycle;
    pub(super) mod session_state;
    pub(super) mod stream_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod image;
    pub(super) mod session_init;
    pub(super) mod stream_event;
    pub(super) mod task_event;
    pub(super) mod tool_permission;
    pub(super) mod turn_result;
}
/// The code: the methods of the request (named as its file), reading frames and writing them.
mod implementations {
    pub(super) mod frame_parsing;
    pub(super) mod frame_writing;
    mod host_request;
}

pub use crate::api::{Incoming, Message, System};
pub use enums::block::Block;
pub use enums::block_start::BlockStart;
pub use enums::cli_request::CliRequest;
pub use enums::host_request::HostRequest;
pub use enums::lifecycle::Lifecycle;
pub use enums::session_state::SessionState;
pub use enums::stream_kind::StreamKind;
pub use implementations::frame_parsing::{commands, models, parse, parse_line};
pub use implementations::frame_writing::{
    context_message, control_error, control_request, control_success, user_message,
};
pub use structs::image::Image;
pub use structs::session_init::Init;
pub use structs::stream_event::StreamEvent;
pub use structs::task_event::TaskEvent;
pub use structs::tool_permission::ToolPermission;
pub use structs::turn_result::TurnResult;
