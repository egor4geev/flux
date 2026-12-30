use flux_run::TestId;

/// A line of the list of tests: where the keyboard is, what a menu is about. A Go test with cases
/// is a test and a group under one name, so the two are told apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::run::ui::panel) enum ListSpot {
    /// The first line: the whole run.
    #[default]
    All,
    Group(TestId),
    Test(TestId),
}
