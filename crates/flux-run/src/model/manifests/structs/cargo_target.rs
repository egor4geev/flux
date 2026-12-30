/// A program or a library cargo builds of a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::model) struct CargoTarget {
    /// What it is in the manifest and, but for the library, on the command line: `lib`, `bin`,
    /// `test`, `example`, `bench`.
    pub(in crate::model) kind: &'static str,
    pub(in crate::model) name: String,
    /// Its root file from the package's folder.
    pub(in crate::model) source: String,
    /// Its tests are run by the standard harness; otherwise by its own `main`.
    pub(in crate::model) harness: bool,
    pub(in crate::model) features: Vec<String>,
}
