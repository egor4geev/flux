use crate::model::operation::BannerAction;

/// The banner of an operation in progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Banner {
    /// "Merging feature/x into main".
    pub(crate) title: String,
    /// A rebase of several commits: the one being applied, from 1, and how many there are.
    pub(crate) step: Option<(u32, u32)>,
    /// What is in the way, or what to do next.
    pub(crate) text: String,
    /// Conflicts are in the way: the banner is in the warning tone.
    pub(crate) conflicts: bool,
    /// The buttons from left to right: the first is the main one, unless it is Abort.
    pub(crate) actions: Vec<BannerAction>,
}
