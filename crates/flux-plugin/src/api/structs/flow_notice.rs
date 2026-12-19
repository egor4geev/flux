//! Notification sent from the automation engine to remote watchers.

use crate::api::NoticeKind;

/// Notification sent from the automation engine to remote watchers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowNotice {
    pub kind: NoticeKind,
    pub flow_id: Option<String>,
    pub title: String,
    pub body: String,
    pub digest_id: Option<String>,
}
