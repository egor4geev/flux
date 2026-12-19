use std::path::PathBuf;

use flux_fs::watch::Watcher;
use futures::channel::mpsc::unbounded;
use gpui::{App, WeakEntity};

use crate::editor::lsp::LspStore;
use crate::editor::services::lsp::watch::{WatchState, forward, outermost};

impl WatchState {
    /// Watches exactly `roots` (a root under another one is covered by it); none — nothing is
    /// watched.
    pub(crate) fn set_roots(
        &mut self,
        roots: Vec<PathBuf>,
        store: WeakEntity<LspStore>,
        cx: &mut App,
    ) {
        let roots = outermost(roots);
        self.watchers.retain(|root, _| roots.contains(root));
        if roots.is_empty() {
            self.sender = None;
            self._task = None;
            return;
        }
        if self.sender.is_none() {
            let (sender, receiver) = unbounded();
            self._task = Some(cx.spawn(async move |cx| forward(receiver, store, cx).await));
            self.sender = Some(sender);
        }
        let Some(sender) = self.sender.clone() else {
            return;
        };
        for root in roots {
            if self.watchers.contains_key(&root) {
                continue;
            }
            let sender = sender.clone();
            match Watcher::new(&root, move |change| {
                sender.unbounded_send(change).ok();
            }) {
                Ok(watcher) => {
                    self.watchers.insert(root, watcher);
                }
                Err(err) => eprintln!(
                    "flux: can't watch {} for the language servers: {err}",
                    root.display()
                ),
            }
        }
    }
}
