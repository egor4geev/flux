/// Inline markup opened in a text still arriving and not closed yet (`*`, `_`, `~~`, `==`,
/// `:green[`).
pub(in crate::model::transcript) struct OpenMarkup {
    /// Where its opening markers start (byte offset).
    pub(in crate::model::transcript) at: usize,
    /// Byte length of the opening markers.
    pub(in crate::model::transcript) open_len: usize,
    /// Closing markers to append if still open at the end.
    pub(in crate::model::transcript) close: &'static str,
}
