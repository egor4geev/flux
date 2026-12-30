use flux_run::RunConfig;

use crate::run::model::toolbar::MovedConfig;

/// The file is written: what the project has now.
#[derive(Clone, Debug)]
pub(crate) struct ConfigsWritten {
    pub(crate) configs: Vec<RunConfig>,
    pub(crate) selected_id: Option<String>,
    pub(crate) moved: Vec<MovedConfig>,
    /// The text of the file.
    pub(in crate::run::model::toolbar) raw: Option<String>,
}
