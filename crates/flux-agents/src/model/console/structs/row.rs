use crate::api::SessionRef;
use crate::model::console::RowKey;

#[derive(Clone)]
pub(crate) struct Row {
    pub(crate) key: RowKey,
    pub(crate) item: SessionRef,
}
