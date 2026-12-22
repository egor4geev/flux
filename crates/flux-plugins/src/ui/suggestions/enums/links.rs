/// The links at the end of the banner.
#[derive(Clone, Copy)]
pub(in crate::ui::suggestions) enum Links {
    /// Install, or ignore this kind of file.
    Offer,
    /// Downloading: it can be cancelled.
    Cancel,
    /// Installing: nothing to press.
    Busy,
}
