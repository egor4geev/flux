/// One step of a thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// To the next line.
    Over,
    /// Into the call.
    Into,
    /// Out of the function.
    Out,
}
