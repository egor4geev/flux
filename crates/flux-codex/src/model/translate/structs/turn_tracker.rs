/// What is known about the thread's turns besides the active one: enough to tell the end of an old
/// turn from the end of the current one, and a Stop pressed before a turn has a number.
#[derive(Debug, Default)]
pub struct TurnTracker {
    /// Messages on their way to Codex: no answer to their `turn/start` or `turn/steer` yet.
    pub(in crate::model::translate) sending: usize,
    /// How many times Stop was pressed: a message sent before the last press must not run.
    pub(in crate::model::translate) stops: u64,
    /// The turn a new one is being started over: its end doesn't make the chat idle.
    pub(in crate::model::translate) superseded: Option<String>,
    /// The last turn that ended: a late answer or a repeated end doesn't bring it back.
    pub(in crate::model::translate) finished: Option<String>,
}
