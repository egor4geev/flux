use serde::Deserialize;

/// Untrusted page input. An answer or note is a proposal, never proof of a user's action.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "flux", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Ready,
    Fetch { id: u32, url: String },
    FetchBlocked { reason: String },
    Size { width: u32, height: u32 },
    Error { message: String },
    Answer { id: String, choice: usize },
    Note { x: f32, y: f32, text: String },
}
