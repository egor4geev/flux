use std::path::Path;
use std::sync::Arc;

use gpui::{Context, WeakEntity};

use crate::editor::{Editor, git_gutter};

/// The window's repository store bound to [`Editor`] documents.
pub type GitStore = flux_git_store::GitStore<Editor>;

impl flux_git_store::GitDocument for Editor {
    fn git_path(&self) -> Option<&Path> {
        self.document.path()
    }

    fn attach_store(&mut self, store: WeakEntity<GitStore>) {
        self.git.store = Some(store);
    }

    fn update_base(&mut self, base: Option<Arc<str>>, cx: &mut Context<Self>) {
        git_gutter::set_base(self, base, cx);
    }
}
