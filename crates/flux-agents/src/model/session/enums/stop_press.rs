/// What a press of Stop does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::model::session) enum StopPress {
    /// The agent is asked to end its turn, and gets a while for it.
    Ask,
    /// It was asked a moment ago: a double click, or a key held down.
    Repeat,
    /// It was asked and still works: the process ends now.
    Force,
    /// No turn runs here.
    Nothing,
}
