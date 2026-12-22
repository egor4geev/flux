use flux_agent::types::ImageAttachment;

/// What a `user` line of the conversation is.
pub(in crate::services::transcript) enum UserLine {
    /// What the user wrote (a message, a queued one).
    Prompt {
        text: String,
        images: Vec<ImageAttachment>,
    },
    /// A slash command the user ran: `/model opus`.
    Command(String),
    /// What a local command printed.
    Output(String),
    /// A `!` command: of the terminal's bash mode or of Flux (part 10.2).
    Shell(String),
    /// What a `!` command printed, and its exit code when the record has it.
    ShellOutput(String, Option<i32>),
    /// Tool results (and the interruption marks): the session model pairs them with the calls.
    Frame,
}
