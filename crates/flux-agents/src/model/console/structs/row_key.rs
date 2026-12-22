use crate::model::console::{RowId, Section};

/// A row: a session in its group (a saved session shows in "Recent" and in "All").
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct RowKey {
    pub(crate) section: Section,
    pub(crate) id: RowId,
}
