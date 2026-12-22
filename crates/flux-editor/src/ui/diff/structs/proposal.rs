use crate::ui::diff::ProposalOwner;

/// An edit proposed for review: whose it is, and the text proposed (an untouched right side allows
/// Claude's call as it is).
pub(in crate::ui::diff) struct Proposal {
    pub(in crate::ui::diff) owner: ProposalOwner,
    pub(in crate::ui::diff) proposed: String,
    /// The answer went (or the question did): the tab is closing.
    pub(in crate::ui::diff) done: bool,
    /// Accepted or rejected here; a plugin's proposal closed without it is answered `closed`.
    pub(in crate::ui::diff) answered: bool,
}
