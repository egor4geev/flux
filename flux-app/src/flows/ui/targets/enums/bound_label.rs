/// How a bound id is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::flows::ui) enum BoundLabel {
    /// The plugin offers it now.
    Known { title: String, private: bool },
    /// A private target the plugin doesn't show now (its chats are locked).
    Hidden,
    /// Neither offered nor private: removed, or its account signed out.
    Unavailable,
}
