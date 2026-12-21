use std::path::PathBuf;

/// A crash of an earlier run: the report a panic left in the logs' folder.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Crash {
    /// The panic's message.
    pub message: String,
    /// Where it happened: `file:line:column`.
    pub location: String,
    /// The thread that panicked: "main" and the like.
    pub thread: String,
    /// The stack, as Rust prints it.
    pub backtrace: String,
    /// The version of the Flux that crashed (`feedback::build_version`): it may differ from this
    /// one.
    pub version: String,
    /// When, in local time: "2026-10-15 14:03:12".
    pub time: String,
    /// The report's file.
    pub file: PathBuf,
}
