/// How nucleo represented the string it computed the positions over.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::model::fuzzy) enum Haystack {
    /// `Utf32Str::new`: ASCII is byte by byte; otherwise by grapheme (the first character of the
    /// grapheme), but if the first characters of all graphemes are ASCII, byte by byte again.
    Str,
    /// `Utf32String::from`: ASCII is byte by byte, otherwise always by grapheme.
    String,
}
