//! "Start a New Project": the command, the form over the window, and what the window does with a
//! created project.
//!
//! The project opens as any other does (`Workspace::open_project`: this window, a new one, or a
//! question). The window that has it in the end shows its first file, tells what to do next and gives
//! the first task to the agent; a task the agent can't take waits in the field of a new chat.

/// The structs, one per file.
mod structs {
    pub(super) mod opening;
    pub(super) mod waiting;
}
/// The code: the command, the window's part and the wait for the project.
mod implementations {
    pub(super) mod command;
    mod opening;
    pub(super) mod wait;
    mod workspace;
}

pub(super) use implementations::command::new_project_actions;
use implementations::wait::{stop_waiting, waiting_root};
use structs::opening::Opening;
use structs::waiting::Waiting;
