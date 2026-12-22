use std::rc::Rc;

use crate::model::scrollbar::LineMark;

/// The marks of problems and find results by line, for the sources they were found from.
pub struct LineMarks {
    pub(crate) key: u64,
    pub(crate) marks: Rc<Vec<LineMark>>,
}
