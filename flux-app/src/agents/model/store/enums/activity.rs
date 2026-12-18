/// The overall state of the window's sessions: the launchpad's dot, the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    None,
    Idle,
    Working,
    /// A session waits for the user.
    Waiting,
}
