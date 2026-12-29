use flux_run::RunConfig;

/// Events emitted by the `.flux/run.toml` configuration editor modal.
#[derive(Clone, Debug)]
pub(crate) enum RunConfigModalEvent {
    /// The project's `.flux/run.toml` was saved successfully; workspace should reload and select `selected_id`.
    Saved {
        configs: Vec<RunConfig>,
        selected_id: Option<String>,
    },
}
