use flux_update::Manifest;

/// What the last check found.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Nothing newer on the channel than this version.
    Latest,
    /// A newer version.
    Found(Manifest),
    /// The check failed: why, in the interface language.
    Failed(String),
}
