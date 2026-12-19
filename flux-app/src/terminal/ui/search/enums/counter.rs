use gpui::SharedString;

/// The right part of the bar, after the toggles.
pub(in crate::terminal::ui::search) enum Counter {
    None,
    /// «3 of 12».
    Found(SharedString),
    /// "No results" or a regular expression error.
    Error(SharedString),
}
