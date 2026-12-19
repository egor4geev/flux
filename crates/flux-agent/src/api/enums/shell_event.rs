use std::time::Duration;

/// Events emitted by a running `!` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellEvent {
    Stdout(String),
    Stderr(String),
    Exited {
        code: Option<i32>,
        duration: Duration,
    },
}
