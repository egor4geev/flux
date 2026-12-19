use std::path::PathBuf;

use ropey::Rope;

use crate::history::History;
use crate::model::document::LastEdit;
use crate::selection::Selection;

#[derive(Debug)]
pub struct Document {
    pub(in crate::model::document) text: Rope,
    pub(in crate::model::document) selection: Selection,
    pub(in crate::model::document) history: History,
    pub(in crate::model::document) path: Option<PathBuf>,
    pub(in crate::model::document) line_ending: &'static str,
    pub(in crate::model::document) saved_state: u64,
    pub(in crate::model::document) last_edit: Option<LastEdit>,
}
