#[derive(Debug, Clone)]
pub(in crate::model::diff) struct HunkLine {
    pub(in crate::model::diff) tag: char,
    pub(in crate::model::diff) text: String,
    pub(in crate::model::diff) no_newline: bool,
}
