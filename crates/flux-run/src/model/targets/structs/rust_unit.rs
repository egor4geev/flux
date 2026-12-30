/// The target of a crate a file belongs to.
pub(in crate::model::targets) struct RustUnit {
    pub(in crate::model::targets) package: String,
    /// The package's folder from the project, `/` between the names; empty — the project itself.
    pub(in crate::model::targets) folder: String,
    /// `--lib`, `--bin orbit`, `--test launch`.
    pub(in crate::model::targets) choice: Vec<String>,
    /// The target's root file from the project.
    pub(in crate::model::targets) scope: String,
    /// The modules on the way to the file.
    pub(in crate::model::targets) modules: Vec<String>,
}
