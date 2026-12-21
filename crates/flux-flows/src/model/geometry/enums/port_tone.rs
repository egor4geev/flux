#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PortTone {
    TriggerTelegram,
    TriggerTracker,
    Success,
    Accent,
    Info,
    Error,
    Muted,
}
