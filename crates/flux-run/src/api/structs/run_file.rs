use super::run_config::RunConfig;

/// Project run configurations persisted in `.flux/run.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunFile {
    pub configs: Vec<RunConfig>,
}
