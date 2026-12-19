use crate::git::ui::branches::dialogs::Waiter;

/// Who waits for a flow to end — a plugin's `git.new-branch` or `git.checkout` (API 0.3, part
/// 10.3) — and hears once how it ended: done, declined or failed (the user has been told by then,
/// as in the window's own flows). The window's own flows have nobody waiting. A quiet one —
/// `…-quietly` (API 0.6), nobody at the computer — asks nothing: local changes or untracked files
/// in the way end the flow with why, a sentence for the user, and nothing changes.
#[derive(Clone, Default)]
pub(crate) struct Done {
    pub(in crate::git::ui::branches::dialogs) waiter: Option<Waiter>,
    pub(in crate::git::ui::branches::dialogs) quiet: bool,
}
