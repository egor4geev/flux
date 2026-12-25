/// How a value goes into a file: each format escapes it its own way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::project::model::new_project) enum FileFormat {
    Html,
    /// Inside a double-quoted string of JSON, JavaScript, TypeScript, Vue or Python.
    Script,
    /// Inside a double-quoted string of TOML.
    Toml,
    /// No strings to be inside of: only the identifier may stand here, checked by its own rules.
    Plain,
}
