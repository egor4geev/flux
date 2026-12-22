//! `!` shell command runner shared by all agents.
//!
//! Commands run in the project root through the user's shell, streaming decoded UTF-8 output
//! without ANSI escape codes. Stopping a command terminates its entire process group.

/// The enums, one per file.
mod enums {
    pub(super) mod escape;
}
/// The structs, one per file.
mod structs {
    pub(super) mod decoder;
    pub(super) mod shell_command;
}
/// The code: the methods of the types above (named as their files), the spawning of a command and
/// the output text.
mod implementations {
    pub(super) mod command_spawning;
    mod decoder;
    pub(super) mod output_text;
    mod shell_command;
}

pub use crate::api::ShellEvent;
use enums::escape::Escape;
pub use implementations::command_spawning::{spawn, user_shell};
pub use implementations::output_text::{OUTPUT_LIMIT, append, cut, format_prompt_context};
pub use structs::decoder::Decoder;
pub use structs::shell_command::ShellCommand;
