//! Which instance of a plugin it is (API 0.5).

/// Which instance of a plugin it is (API 0.5): a window's, or the plugin's service — one for the
/// whole app (`service = true` in the manifest).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceRole {
    /// The instance of a window: the window's id, unique in the process.
    Window(u64),
    /// The plugin's service: no window, no project.
    Service,
}
