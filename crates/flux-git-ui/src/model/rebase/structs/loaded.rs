use crate::model::rebase::Row;

/// A plan read for the dialog: its rows (newest first) and the commit it goes onto (`None` — from
/// the root commit).
pub struct Loaded {
    pub(crate) rows: Vec<Row>,
    pub(crate) onto: Option<String>,
}
