/// How far a text moves an LSP position: line breaks passed (`\r\n` counts once) and UTF-16 units
/// after the last one.
#[derive(Default)]
pub(in crate::services::sync) struct Advance {
    pub(in crate::services::sync) lines: u32,
    /// UTF-16 units since the last line break, or since the start if there was none.
    pub(in crate::services::sync) units: u32,
    /// The last character fed was `\r`: a `\n` right after it completes the same break.
    pub(in crate::services::sync) after_cr: bool,
}
