use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::api::NotificationKind;
use crate::model::FlowId;

/// Notification sent to Flux's notification center and optionally `flux.remote`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowNotification {
    pub kind: NotificationKind,
    pub flow_id: Option<FlowId>,
    pub title: String,
    pub body: String,
    pub send_to_remote: bool,
    pub metadata: BTreeMap<String, String>,
}
