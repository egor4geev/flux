use std::time::SystemTime;

use crate::model::session::{AgentSender, UserEntry};
use crate::types::ImageAttachment;

impl UserEntry {
    pub(in crate::model::session) fn sent(
        uuid: Option<String>,
        text: String,
        images: Vec<ImageAttachment>,
        queued: bool,
        sender: Option<AgentSender>,
    ) -> Self {
        Self {
            uuid,
            text,
            images,
            queued,
            sender,
            cancelled: false,
            at: Some(SystemTime::now()),
        }
    }
}
