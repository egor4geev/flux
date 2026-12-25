/// Something the page looks at, in the order of its rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Check {
    SettingsFile,
    /// The network, by the catalog of plugins.
    Catalog,
    Git,
    /// An agent's program, by the agent's id.
    Agent(String),
    LanguageServers,
}
