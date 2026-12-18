use serde::{Deserialize, Serialize};

/// Local-time quiet hours (`start_hour:start_minute` to `end_hour:end_minute`).
/// Supports wrap across midnight (e.g. `23:00` to `09:00`).
/// When `start == end`, quiet hours are considered disabled (never active).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuietHours {
    pub start_hour: u8,
    pub start_minute: u8,
    pub end_hour: u8,
    pub end_minute: u8,
}
