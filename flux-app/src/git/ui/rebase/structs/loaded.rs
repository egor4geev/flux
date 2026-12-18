use crate::git::ui::rebase::Row;

/// A plan read for the dialog: its rows (newest first) and the commit it goes onto (`None` — from
/// the root commit).
pub(in crate::git::ui::rebase) struct Loaded {
    pub(in crate::git::ui::rebase) rows: Vec<Row>,
    pub(in crate::git::ui::rebase) onto: Option<String>,
}
