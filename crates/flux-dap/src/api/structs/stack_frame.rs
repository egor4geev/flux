use super::frame_id::FrameId;
use super::place::Place;

/// A call on the stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackFrame {
    pub id: FrameId,
    /// The function.
    pub name: String,
    /// Where it stands; none — its code is in no file.
    pub place: Option<Place>,
    /// What the adapter calls the code when it is in no file: `<node_internals>/loader`.
    pub source: Option<String>,
    /// Not the project's code: a library, the system, the runtime.
    pub library: bool,
    /// Not a call but a line between them: `await in …`.
    pub label: bool,
}
