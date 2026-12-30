use flux_run::RunConfig;

/// What goes to `.flux/run.toml` at once.
#[derive(Clone, Debug)]
pub(crate) struct ConfigWrite {
    pub(in crate::run::model::toolbar) baseline_raw: Option<String>,
    /// The whole file: each configuration as it was when the window opened, and as it is from now on.
    pub(in crate::run::model::toolbar) entries: Vec<(RunConfig, RunConfig)>,
    /// The id of the one chosen in the toolbar afterwards; none — the first.
    pub(in crate::run::model::toolbar) select: Option<String>,
}
