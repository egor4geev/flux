use crate::git::model::rebase::Row;

/// A plan read for the dialog: its rows (newest first) and the commit it goes onto (`None` — from
/// the root commit).
pub(in crate::git) struct Loaded {
    pub(in crate::git) rows: Vec<Row>,
    pub(in crate::git) onto: Option<String>,
}
