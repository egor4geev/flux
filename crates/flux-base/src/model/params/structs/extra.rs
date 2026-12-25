use gpui::SharedString;

/// What a page shows besides its parameters: a fact, a state, a button. The search finds it and leads to
/// its place on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extra {
    /// The place on the page, as the page names it ([`Param::id`](crate::params::Param) for parameters).
    pub id: SharedString,
    pub label: SharedString,
    /// What it is, in a sentence; may be empty.
    pub hint: SharedString,
    /// More words the search finds it by.
    pub words: SharedString,
}
