use crate::api::SessionRef;
use crate::model::console::{ConsoleRowKind, RowKey};

/// A projected row ready for the Agents console view.
#[derive(Clone)]
pub(crate) struct ProjectedRow {
    pub(crate) key: RowKey,
    pub(crate) kind: ConsoleRowKind,
    pub(crate) item: Option<SessionRef>,
}
