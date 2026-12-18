use std::rc::Rc;

use crate::editor::ui::scrollbar::LineMark;

/// The marks of problems and find results by line, for the sources they were found from.
pub(in crate::editor::ui::scrollbar) struct LineMarks {
    pub(in crate::editor::ui::scrollbar) key: u64,
    pub(in crate::editor::ui::scrollbar) marks: Rc<Vec<LineMark>>,
}
