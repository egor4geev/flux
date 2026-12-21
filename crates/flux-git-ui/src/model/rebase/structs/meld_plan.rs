use flux_git::RebaseEntry;

/// What Fixup… / Squash Into… needs: the plan from the oldest commit involved, the commit it goes
/// onto, and the messages of the commits that meld (for a squash).
pub(crate) struct MeldPlan {
    pub(crate) plan: Vec<RebaseEntry>,
    pub(crate) onto: Option<String>,
    pub(crate) messages: Vec<String>,
}
