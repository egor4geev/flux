/// What a check says, in the interface language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Finding {
    /// Nothing asked yet: Flux finds it out when it needs it, or by Check Everything.
    Unknown,
    Checking,
    Good(String),
    /// Works, but something is missing for a part of it.
    Attention(String),
    Broken(String),
}
