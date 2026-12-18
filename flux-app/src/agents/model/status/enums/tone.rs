/// How a [`Phrase`](crate::agents::status::Phrase) is tinted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Accent,
    Warning,
    Success,
    Error,
    Muted,
}
