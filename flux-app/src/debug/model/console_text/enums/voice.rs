/// Who says a line of the console.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Voice {
    /// The program, or what builds it, with colors of its own.
    Program,
    /// Its errors.
    Error,
    /// The user has asked it.
    Question,
    /// The agent that debugs has asked it.
    AgentQuestion,
    /// The answer to that.
    Answer,
    /// Why there is no answer.
    Refusal,
    /// A breakpoint with a message, or the debugger, and it wants to be heard.
    Message,
    /// The debugger about its work.
    Aside,
}
