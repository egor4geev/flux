//! How the plugin wants the computer awake.

/// How the plugin wants the computer awake. Flux keeps it awake while any plugin asks; closing a
/// laptop's lid still puts it to sleep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AwakeMode {
    /// As the system decides.
    #[default]
    Off,
    /// No sleep on its own while Flux runs.
    Always,
    /// The same, only while on the power adapter.
    OnPower,
}
