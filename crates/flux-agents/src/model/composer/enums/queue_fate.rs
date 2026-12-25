/// What became of a message taken out of the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QueueFate {
    /// The agent hasn't answered yet.
    Waiting,
    /// It is out of the queue: the agent won't read it.
    Out,
    /// Its turn began before it could be taken.
    Gone,
}
