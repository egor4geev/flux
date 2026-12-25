/// What a message written while the agent waits answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplyKind {
    /// A call or an edit: the message declines it and says what to do instead.
    Permission,
    /// A plan: the message says what to change in it.
    Plan,
    /// A question: the message is the user's own answer.
    Question,
}
