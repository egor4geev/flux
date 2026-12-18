/// What a key did to a tree.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::plugins::ui::view) enum TreeMove {
    /// A row was expanded (`true`) or collapsed.
    Toggled(String, bool),
    /// The selection moved to the visible row at the index.
    Selected(usize, String),
    None,
}
