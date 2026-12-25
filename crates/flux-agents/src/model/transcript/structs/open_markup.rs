/// Bold or italic opened in a text still arriving and not closed yet.
pub(in crate::model::transcript) struct OpenMarkup {
    /// Where its markers start.
    pub(in crate::model::transcript) at: usize,
    pub(in crate::model::transcript) marker: char,
    /// How many of them there are.
    pub(in crate::model::transcript) run: usize,
}
