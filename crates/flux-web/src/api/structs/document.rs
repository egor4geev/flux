use serde_json::Value;
use std::sync::Arc;

/// Inert source and its latest data. Constructing one does not start a system engine.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub(crate) preview: Option<crate::PreviewTarget>,
    pub(in crate::api) html: Arc<str>,
    pub(in crate::api) data: Arc<Value>,
}
