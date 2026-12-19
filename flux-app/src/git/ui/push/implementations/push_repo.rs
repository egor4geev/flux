use gpui::App;

use crate::git::ui::push::PushRepo;

impl PushRepo {
    pub(in crate::git::ui::push) fn remote_name(&self) -> Option<&str> {
        self.remote
            .and_then(|index| self.remotes.get(index))
            .map(|remote| remote.name.as_str())
    }

    /// Something can go: a branch, a remote, a target, and commits or a new branch.
    pub(in crate::git::ui::push) fn pushable(&self, cx: &App) -> bool {
        self.branch.is_some()
            && self.remote.is_some()
            && !self.target.read(cx).text().trim().is_empty()
            && (!self.commits.is_empty() || !self.exists)
    }
}
