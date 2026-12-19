/// Update Project's method for the current branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateMethod {
    Merge,
    Rebase,
}
