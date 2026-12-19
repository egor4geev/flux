use std::rc::Rc;

use crate::editor::model::scrollbar::LineMark;

/// The marks of problems and find results by line, for the sources they were found from.
pub(in crate::editor) struct LineMarks {
    pub(in crate::editor) key: u64,
    pub(in crate::editor) marks: Rc<Vec<LineMark>>,
}
