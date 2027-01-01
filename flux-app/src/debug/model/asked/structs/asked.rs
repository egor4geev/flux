/// The expressions of the console, the last ones; ↑ and ↓ go through them.
#[derive(Debug, Default)]
pub(crate) struct Asked {
    pub(in crate::debug::model::asked) all: Vec<String>,
    /// The one in the field; nothing — the field is the user's own.
    pub(in crate::debug::model::asked) at: Option<usize>,
    /// What was in the field before the first ↑.
    pub(in crate::debug::model::asked) own: String,
}
