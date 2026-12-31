/// The text without its escape sequences. Places in it are counted in bytes from its very beginning,
/// also when that is gone already.
#[derive(Debug, Default)]
pub(in crate::model::transcript) struct PlainText {
    pub(in crate::model::transcript) kept: String,
    /// Bytes gone from the beginning.
    pub(in crate::model::transcript) gone: usize,
    /// More than this isn't kept.
    pub(in crate::model::transcript) limit: usize,
    /// Where the text of the program that writes now begins.
    pub(in crate::model::transcript) began: usize,
    /// Where the last line begins.
    pub(in crate::model::transcript) line: usize,
    /// Up to here it has been read: this can't be written over any more.
    pub(in crate::model::transcript) read: usize,
    /// The cursor is back at the beginning of the line: what comes now is written over it.
    pub(in crate::model::transcript) returned: bool,
    /// A full-screen program draws: its screen isn't text to read on.
    pub(in crate::model::transcript) full_screen: bool,
}
