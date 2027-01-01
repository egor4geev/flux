use std::path::PathBuf;

/// A program cargo has built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Artifact {
    pub(crate) name: String,
    /// `bin`, `test`, `example`, `bench`, `lib`: what its source is, not how it is built.
    pub(crate) kind: String,
    /// Its root file.
    pub(crate) source: PathBuf,
    pub(crate) manifest: PathBuf,
    pub(crate) program: PathBuf,
    /// It is the tests of its source.
    pub(crate) test: bool,
    /// It knows its lines and variables.
    pub(crate) debuggable: bool,
}
