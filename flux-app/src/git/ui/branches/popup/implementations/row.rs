use crate::git::ui::branches::popup::{BranchRow, NodeKey, Row, RowKind};

impl Row {
    pub(in crate::git::ui::branches::popup) fn new(
        kind: RowKind,
        depth: usize,
        label: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            depth,
            label: label.into(),
            positions: Vec::new(),
            score: 0,
            expanded: false,
        }
    }

    pub(in crate::git::ui::branches::popup) fn node(&self) -> Option<NodeKey> {
        match &self.kind {
            RowKind::Repo { repo, .. } => Some(NodeKey::Repo(*repo)),
            RowKind::Section { repo, section, .. } => Some(NodeKey::Section(*repo, *section)),
            RowKind::Folder {
                repo,
                section,
                path,
            } => Some(NodeKey::Folder(*repo, *section, path.clone())),
            _ => None,
        }
    }

    pub(in crate::git::ui::branches::popup) fn selectable(&self) -> bool {
        !matches!(self.kind, RowKind::Note(_))
    }

    pub(in crate::git::ui::branches::popup) fn branch(&self) -> Option<&BranchRow> {
        match &self.kind {
            RowKind::Branch(branch) => Some(branch),
            _ => None,
        }
    }
}
