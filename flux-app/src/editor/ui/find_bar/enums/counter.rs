use gpui::SharedString;

/// The right part of the find bar, after the toggles.
pub(in crate::editor::ui::find_bar) enum Counter {
    None,
    /// «3 of 12», «12 results».
    Found(SharedString),
    /// "No results" or a regular expression error.
    Error(SharedString),
}
