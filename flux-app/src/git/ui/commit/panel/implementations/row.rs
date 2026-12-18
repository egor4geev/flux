use crate::git::ui::commit::panel::{Row, RowKind};

impl Row {
    pub(in crate::git::ui::commit::panel) fn expandable(&self) -> bool {
        !matches!(self.kind, RowKind::File { .. })
    }
}
