use std::collections::BTreeMap;

use crate::model::drafts::Draft;

/// The messages being written, by project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DraftBook {
    pub(in crate::model::drafts) projects: BTreeMap<String, Vec<Draft>>,
}
