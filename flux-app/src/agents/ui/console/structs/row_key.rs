use crate::agents::ui::console::{RowId, Section};

/// A row: a session in its group (a saved session shows in "Recent" and in "All").
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::agents::ui::console) struct RowKey {
    pub(in crate::agents::ui::console) section: Section,
    pub(in crate::agents::ui::console) id: RowId,
}
