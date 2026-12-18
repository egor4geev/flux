use flux_git::RebaseEntry;

/// What Fixup… / Squash Into… needs: the plan from the oldest commit involved, the commit it goes
/// onto, and the messages of the commits that meld (for a squash).
pub(in crate::git::ui::rebase) struct MeldPlan {
    pub(in crate::git::ui::rebase) plan: Vec<RebaseEntry>,
    pub(in crate::git::ui::rebase) onto: Option<String>,
    pub(in crate::git::ui::rebase) messages: Vec<String>,
}
