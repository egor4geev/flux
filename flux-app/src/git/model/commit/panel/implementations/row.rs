use crate::git::model::commit::panel::{Row, RowKind};

impl Row {
    pub(in crate::git) fn expandable(&self) -> bool {
        !matches!(self.kind, RowKind::File { .. })
    }
}
