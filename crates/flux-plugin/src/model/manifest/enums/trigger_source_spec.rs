use serde::Deserialize;

/// Who authored events emitted by a declared trigger (API 0.8).
/// Enforced by Flux in `automation.emit` so a trigger declared `other-person` can never spoof
/// `author` to unlock full autonomy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TriggerSourceSpec {
    /// Fail-closed default: events carry text written by another person.
    #[default]
    OtherPerson,
    /// Events always come from the Flux user themselves.
    Author,
    /// Internal / timer / system events.
    System,
    /// Events may carry either user or other-person text; Flux honors the plugin's per-event source.
    Mixed,
}
