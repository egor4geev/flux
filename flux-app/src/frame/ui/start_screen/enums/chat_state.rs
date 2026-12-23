/// How a chat of the list is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::frame::ui::start_screen) enum ChatState {
    /// It waits for the user's answer.
    Waiting,
    Working,
    /// Its last turn is over, in an open window.
    Done,
    Failed,
    /// From the history: nothing runs.
    Saved,
}
