use std::collections::HashMap;

use flux_run::RunConfig;

use crate::run::model::toolbar::{ConfigForm, EditingTarget};

/// All the configurations in the window that edits them, with the changes nobody has saved yet: they
/// live as long as the window does, whichever configuration is in the form.
#[derive(Clone, Debug)]
pub(crate) struct ConfigBook {
    /// The file as it was read: it may have been changed by hand since.
    pub(in crate::run::model::toolbar) baseline_raw: Option<String>,
    pub(in crate::run::model::toolbar) saved: Vec<RunConfig>,
    pub(in crate::run::model::toolbar) auto: Vec<RunConfig>,
    pub(in crate::run::model::toolbar) new: Vec<RunConfig>,
    /// Only the forms that differ from their configurations.
    pub(in crate::run::model::toolbar) edits: HashMap<EditingTarget, ConfigForm>,
    /// The one in the form.
    pub(in crate::run::model::toolbar) current: EditingTarget,
}
