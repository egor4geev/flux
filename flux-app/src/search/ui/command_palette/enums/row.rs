use flux_search::FuzzyMatch;

/// A row of the list: a group's heading (with an empty query and something used), translated, or
/// a command.
pub(in crate::search::ui::command_palette) enum Row {
    Heading(&'static str),
    Command(FuzzyMatch),
}
