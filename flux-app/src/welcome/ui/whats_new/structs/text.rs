/// A text in English and, if the notes have it, in Russian.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub(in crate::welcome::ui::whats_new) en: String,
    pub(in crate::welcome::ui::whats_new) ru: Option<String>,
}
