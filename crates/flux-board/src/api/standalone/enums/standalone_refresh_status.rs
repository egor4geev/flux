/// Lifecycle of an explicit "Refresh data" request in standalone view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum StandaloneRefreshStatus {
    #[default]
    Idle,
    /// Refresh request has been emitted to the host and is awaiting updated data.
    Refreshing,
    /// Host confirmed fresh data arrived.
    Fresh,
    /// Host reported a refresh failure.
    Failed(String),
}
