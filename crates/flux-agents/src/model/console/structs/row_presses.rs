use crate::api::{LiveRunAction, LiveRunId};

/// What can be pressed in a session's row.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RowPresses {
    /// The request the row asks about and which of its questions is in sight.
    pub(crate) asks: Option<(String, usize)>,
    /// The buttons of its strips, in the order the number keys take them after the answers.
    pub(crate) strips: Vec<(LiveRunId, LiveRunAction)>,
    /// The strips with a scale: they are taller, and what is under them stands lower.
    pub(crate) scales: Vec<LiveRunId>,
}
