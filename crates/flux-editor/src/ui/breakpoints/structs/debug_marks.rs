use gpui::{Pixels, Point};

use crate::api::{BreakpointMark, ExecutionMark, InlineValue};

/// What the debugger shows in an editor, and the mouse over the breakpoints' place.
#[derive(Default)]
pub(in crate::ui) struct DebugMarks {
    /// By line. `None` — the file has no debugger: it has no place for breakpoints either.
    pub(in crate::ui::breakpoints) breakpoints: Option<Vec<BreakpointMark>>,
    pub(in crate::ui::breakpoints) execution: Option<ExecutionMark>,
    /// By line.
    pub(in crate::ui::breakpoints) values: Vec<InlineValue>,
    /// The line a breakpoint is to be set at, once its settings are written.
    pub(in crate::ui::breakpoints) watched: Option<usize>,
    /// How high the mouse is, while it is over the breakpoints' place.
    pub(in crate::ui::breakpoints) pointer: Option<Pixels>,
    /// The line pressed there, and where: a click, unless the mouse leaves first.
    pub(in crate::ui::breakpoints) pressed: Option<(usize, Point<Pixels>)>,
}
