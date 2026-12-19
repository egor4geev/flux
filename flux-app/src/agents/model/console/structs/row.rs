use crate::agents::api::SessionRef;
use crate::agents::model::console::RowKey;

#[derive(Clone)]
pub(in crate::agents) struct Row {
    pub(in crate::agents) key: RowKey,
    pub(in crate::agents) item: SessionRef,
}
