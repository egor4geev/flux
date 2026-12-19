use flux_git::Ref;

use crate::git::model::branches::popup::{BranchRow, Section};

impl BranchRow {
    pub(in crate::git::model::branches::popup) fn of(
        repo: usize,
        section: Section,
        reference: &Ref,
        favorite: bool,
    ) -> Self {
        Self {
            repo,
            section,
            kind: reference.kind,
            name: reference.name.clone(),
            current: reference.current,
            favorite,
            ahead: reference.ahead,
            behind: reference.behind,
            upstream: reference.upstream.clone(),
        }
    }
}
