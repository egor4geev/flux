/// Where an adapter comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum AdapterOrigin {
    #[default]
    Flux,
    /// The plugin by its id.
    Plugin(String),
    /// The project's `.flux/debug.toml`.
    Project,
}
