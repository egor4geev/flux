use crate::agents::model::console::{RowId, Section};

/// A row: a session in its group (a saved session shows in "Recent" and in "All").
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::agents) struct RowKey {
    pub(in crate::agents) section: Section,
    pub(in crate::agents) id: RowId,
}
