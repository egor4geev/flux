use flux_run::RunKind;

use crate::run::model::toolbar::EnvField;

/// A configuration as the fields of the window show it: every text in one line.
#[derive(Clone, Debug)]
pub(crate) struct ConfigForm {
    pub(crate) name: String,
    pub(crate) kind: RunKind,
    pub(crate) command: String,
    pub(crate) cwd: String,
    pub(crate) pre_launch: String,
    pub(crate) env: Vec<EnvField>,
}
