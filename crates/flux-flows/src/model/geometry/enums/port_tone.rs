#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PortTone {
    TriggerTelegram,
    TriggerTracker,
    TriggerTimer,
    Success,
    Accent,
    Info,
    Error,
    Muted,
}
