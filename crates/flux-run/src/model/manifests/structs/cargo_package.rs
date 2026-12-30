use std::path::PathBuf;

/// A folder with a `Cargo.toml`: a package, a workspace, or both.
pub(in crate::model) struct CargoPackage {
    pub(in crate::model::manifests) folder: PathBuf,
    pub(in crate::model::manifests) manifest: toml::Table,
}
