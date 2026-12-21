//! One line of a plugin's log.

use std::time::SystemTime;

use crate::api::log::Level;

#[derive(Debug, Clone, PartialEq)]
pub struct LogLine {
    pub time: SystemTime,
    pub level: Level,
    pub text: String,
}
