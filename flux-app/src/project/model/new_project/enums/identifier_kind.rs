use serde::Deserialize;

/// Whose rules the project's identifier follows. A preset without a manifest has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum IdentifierKind {
    Cargo,
    Npm,
    /// The module's path: `example.com/atlas`.
    Go,
    /// A Flux plugin: a Cargo package whose name is also a part of the plugin's id.
    Plugin,
}
