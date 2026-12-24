/// What the banner of an operation in progress offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BannerAction {
    /// The Conflicts dialog.
    Resolve,
    Continue,
    Skip,
    Abort,
}
