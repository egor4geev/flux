use crate::api::{Location, ProblemVisit};

/// What the Problems panel asks of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum ProblemsEvent {
    /// Go to a problem: its file opens with the caret there.
    Open {
        location: Location,
        visit: ProblemVisit,
    },
    /// Esc: the keyboard goes back to the document.
    FocusEditor,
    /// The panel closes.
    Hide,
}
