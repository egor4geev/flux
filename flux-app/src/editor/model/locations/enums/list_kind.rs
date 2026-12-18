/// What the list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ListKind {
    Definitions,
    /// Usages of the symbol (its name, if the cursor was on a word).
    Usages {
        symbol: Option<String>,
    },
}
