use super::super::enums::output_kind::OutputKind;
use super::place::Place;
use super::variables_ref::VariablesRef;

/// Something printed: by the program, by the adapter, by a breakpoint with a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DebugOutput {
    pub kind: OutputKind,
    /// As it came: a part of a line, or several.
    pub text: String,
    /// Where it was printed.
    pub place: Option<Place>,
    /// What was printed has parts to look into (an object given to `console.log`).
    pub children: Option<VariablesRef>,
}
