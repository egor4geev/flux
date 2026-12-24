use gpui::{App, Entity};

use crate::ui::push::{PushRepo, Pushed};
use flux_base::input::TextInput;

impl PushRepo {
    /// A repository whose remotes and commits aren't read yet.
    pub(in crate::ui::push) fn new(pushed: Pushed, target: Entity<TextInput>) -> Self {
        let Pushed {
            index,
            repo,
            branch,
            upstream,
            local_rev,
        } = pushed;
        let folder = repo.work_dir.file_name().unwrap_or_default();
        Self {
            index,
            name: folder.to_string_lossy().into_owned(),
            repo,
            branch,
            local_rev,
            upstream,
            remotes: Vec::new(),
            remote: None,
            target,
            exists: true,
            commits: Vec::new(),
            checked: false,
            loading: true,
            error: None,
            reload: None,
        }
    }

    pub(in crate::ui::push) fn remote_name(&self) -> Option<&str> {
        self.remote
            .and_then(|index| self.remotes.get(index))
            .map(|remote| remote.name.as_str())
    }

    /// Something can go: a branch, a remote, a target, and commits or a new branch.
    pub(in crate::ui::push) fn pushable(&self, cx: &App) -> bool {
        self.aimed(cx) && (!self.commits.is_empty() || !self.exists)
    }

    /// The push takes this repository: it is chosen, or has only tags to send.
    pub(in crate::ui::push) fn goes(&self, tags: bool, cx: &App) -> bool {
        match self.pushable(cx) {
            true => self.checked,
            false => tags && !self.loading && self.aimed(cx),
        }
    }

    fn aimed(&self, cx: &App) -> bool {
        self.branch.is_some()
            && self.remote.is_some()
            && !self.target.read(cx).text().trim().is_empty()
    }
}
