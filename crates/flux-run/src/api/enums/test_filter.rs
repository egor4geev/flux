/// Which tests a list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TestFilter {
    #[default]
    All,
    Failed,
    Passed,
}
