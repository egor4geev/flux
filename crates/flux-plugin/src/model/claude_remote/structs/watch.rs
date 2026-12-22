/// An instance's place among the watchers: it leaves when dropped — `watch(false)`, or the
/// instance's store is gone (its thread ended, or it started again on a new project and has to
/// watch again).
pub(crate) struct Watch {
    pub(in crate::model::claude_remote) token: u64,
}
