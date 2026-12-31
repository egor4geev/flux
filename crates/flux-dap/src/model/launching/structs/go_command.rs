/// `go run` or `go test`, taken apart the way Delve is told it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct GoCommand {
    pub(crate) test: bool,
    /// `-C`: the folder everything else is read from.
    pub(crate) folder: Option<String>,
    /// Packages, or files of one; empty — the package of the folder.
    pub(crate) packages: Vec<String>,
    /// The keys of the build, for `go build`.
    pub(crate) build: Vec<String>,
    /// The arguments of the program; of a test program — its keys: `-test.run`.
    pub(crate) args: Vec<String>,
}
