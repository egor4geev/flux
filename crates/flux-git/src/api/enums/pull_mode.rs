/// How the incoming commits join the current branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PullMode {
    #[default]
    Merge,
    Rebase,
    /// Only when the branch can simply move forward.
    FastForwardOnly,
}
