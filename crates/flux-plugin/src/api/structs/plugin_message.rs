//! A message of an instance to its window.

use std::sync::Arc;

use crate::api::MessageKind;

/// A message of an instance to its window.
#[derive(Debug)]
pub struct PluginMessage {
    /// The plugin's id.
    pub plugin: Arc<str>,
    pub kind: MessageKind,
}
