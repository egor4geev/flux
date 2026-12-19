use std::time::SystemTime;

use crate::types::ImageAttachment;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserEntry {
    pub uuid: Option<String>,
    pub text: String,
    pub images: Vec<ImageAttachment>,
    pub queued: bool,
    pub cancelled: bool,
    pub at: Option<SystemTime>,
}
