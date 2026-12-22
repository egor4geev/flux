/// What to do with an isolated worktree when the subagent finishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SubagentWorktree {
    #[default]
    Ask,
    Keep,
    Delete,
}
