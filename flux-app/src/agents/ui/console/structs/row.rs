use crate::agents::api::SessionRef;
use crate::agents::ui::console::RowKey;

#[derive(Clone)]
pub(in crate::agents::ui::console) struct Row {
    pub(in crate::agents::ui::console) key: RowKey,
    pub(in crate::agents::ui::console) item: SessionRef,
}
