/// Who cut the running turn short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::model::session) enum InterruptedBy {
    User,
    /// The agent that gave the task: a letter about its own stop would only wake it.
    Parent,
}
