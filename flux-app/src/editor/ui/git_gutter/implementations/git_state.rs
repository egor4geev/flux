use flux_core::Rope;
use flux_git::Hunk;

use crate::editor::ui::git_gutter::{GitState, compute};

impl GitState {
    /// The hunks, exact for the current text: a pending computation is done now (actions that act on
    /// lines can't use shifted ones).
    pub fn exact_hunks<'a>(&'a mut self, text: &Rope) -> &'a [Hunk] {
        if !self.fresh {
            self.hunks = match &self.base {
                Some(base) => compute(base, text),
                None => Vec::new(),
            };
            self.fresh = true;
            self.version += 1;
            self.task = None;
        }
        &self.hunks
    }
}
