use serde::Deserialize;

/// An action at a Claude session in the pult (API 0.6, `[[claude-actions]]`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ClaudeActionSpec {
    /// Lowercase letters, digits and dashes: "telegram".
    pub id: String,
    /// For people (translated by the plugin's locales): "Continue in Telegram".
    pub title: String,
    /// A named icon, as in tool windows; none — the plugin's.
    pub icon: Option<String>,
}
