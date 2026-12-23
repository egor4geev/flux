/// Where the preview of a result is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::search) enum PreviewPlace {
    /// To the right of the results: in a wide window.
    Beside,
    Below,
    /// Too low for both.
    Hidden,
}
