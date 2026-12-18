use std::time::Instant;

use crate::model::document::EditKind;
use crate::selection::Selection;

#[derive(Debug)]
pub(in crate::model::document) struct LastEdit {
    pub(in crate::model::document) kind: EditKind,
    pub(in crate::model::document) at: Instant,
    pub(in crate::model::document) selection_after: Selection,
}
