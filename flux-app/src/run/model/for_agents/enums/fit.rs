/// How well a name fits a test: the first is the best.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::run::model::for_agents) enum Fit {
    /// The scope and the path, as an answer writes them.
    Whole,
    Path,
    /// The test's own name.
    Last,
    /// A part of the path.
    Part,
}
