//! The identity of a plugin window.

/// A plugin's window: the plugin's id and the window's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedWindow {
    pub plugin: String,
    pub window: String,
}
