use gpui::SharedString;

/// The outcome of the last search, for the counter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::terminal::ui::search) enum Status {
    /// The query is empty.
    #[default]
    Idle,
    /// `truncated`: there are more matches than the terminal collects.
    Found { truncated: bool },
    /// The regular expression doesn't compile.
    Error(SharedString),
}
