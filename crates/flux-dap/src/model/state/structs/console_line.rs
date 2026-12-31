use crate::{OutputKind, Place, VariablesRef};
/// A possibly incomplete console line, without its final line ending.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsoleLine {
    /// Monotonically increasing within the console.
    pub number: u64,
    /// Origin of the first fragment.
    pub kind: OutputKind,
    /// Text assembled from output fragments.
    pub text: String,
    /// Location supplied by the adapter.
    pub place: Option<Place>,
    /// Object printed by the program, if expandable.
    pub children: Option<VariablesRef>,
}
