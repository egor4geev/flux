use crate::model::commit::panel::{Row, RowKind};

impl Row {
    pub(crate) fn expandable(&self) -> bool {
        !matches!(self.kind, RowKind::File { .. })
    }
}
