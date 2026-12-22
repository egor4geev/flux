use crate::SettingKind;

/// Declarative definition of an agent-specific setting field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingField {
    /// JSON key stored in [`AgentSettings::custom`].
    ///
    /// [`AgentSettings::custom`]: crate::AgentSettings::custom
    pub key: String,
    /// Human-readable label (English source string for `i18n::tr`).
    pub label: String,
    /// Optional secondary explanation shown below the label.
    pub description: Option<String>,
    pub kind: SettingKind,
}
