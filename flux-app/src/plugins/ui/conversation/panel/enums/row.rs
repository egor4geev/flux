/// A row of a tab's list.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::plugins::ui::conversation::panel) enum Row {
    /// A section's heading (by the section's index).
    Heading(usize),
    /// A section's items `start..end`, in a row `height` tall.
    Items {
        section: usize,
        start: usize,
        end: usize,
        height: f32,
    },
    /// The plugin is loading (the first content, the next page): a spinner.
    Loading,
    /// Nothing in the tab, or nothing found.
    Empty,
}
