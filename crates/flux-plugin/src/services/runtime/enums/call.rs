use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::api::events::Event;
use crate::api::types::CommandContext;

/// A call posted to the plugin's thread.
pub(in crate::services::runtime) enum Call {
    Command(String, CommandContext),
    Event(Box<Event>),
    Settings(Map<String, Value>),
    Root(Option<PathBuf>),
    Stop,
}
