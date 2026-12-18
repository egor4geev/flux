use flux_git::Outcome;

/// A finished checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckoutDone {
    /// After a smart checkout: how the stashed changes came back (`Conflicts` — files to resolve,
    /// the stash is kept), and the stash's commit.
    pub unstash: Option<(Outcome, String)>,
}
