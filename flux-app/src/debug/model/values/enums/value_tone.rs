/// What a value looks like: the program's language isn't known here, only how debuggers write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ValueTone {
    /// In quotes.
    Text,
    Number,
    /// `true`, `None`, `undefined`.
    Word,
    /// Everything with parts, and what isn't known.
    Plain,
}
