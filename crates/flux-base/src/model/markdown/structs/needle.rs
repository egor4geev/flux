/// What a search looks for in the drawn texts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Needle {
    /// The query; lowercased unless the case matters.
    pub(in crate::model::markdown) chars: Vec<char>,
    pub(in crate::model::markdown) case_sensitive: bool,
}
