/// A test as its runner finds it, or a group of tests: then `path` is only the beginning of
/// theirs. The marks in the code and the runner's output name a test the same way.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TestId {
    /// Where the runner starts from, relative to the project, with `/` between the names: the root
    /// file of a crate's target (`crates/a/src/lib.rs`, `tests/cli.rs`), a Go package's folder
    /// (`.` for the project's own), a file with tests.
    pub scope: String,
    /// The names down to the test: modules, `describe`s, classes, the test itself, its cases
    /// (subtests, parameters). Empty — everything in the scope.
    pub path: Vec<String>,
}
