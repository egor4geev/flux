use flux_run::RunConfig;

/// Disk snapshot captured when opening the `.flux/run.toml` editor modal.
#[derive(Clone, Debug)]
pub(crate) struct EditorSnapshot {
    /// Exact contents of `.flux/run.toml` at modal open time (`None` when file did not exist).
    pub(crate) baseline_raw: Option<String>,
    /// Persisted project configurations parsed from `.flux/run.toml`.
    pub(crate) saved_project: Vec<RunConfig>,
    /// Auto-detected project targets.
    pub(crate) auto_configs: Vec<RunConfig>,
    /// Non-empty when `.flux/run.toml` exists on disk but could not be read or parsed; saving and
    /// deleting are blocked until the file is fixed so existing data is never overwritten.
    pub(crate) load_error: Option<String>,
}
