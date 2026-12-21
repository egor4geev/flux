use std::io;

use notify::{EventKind, RecursiveMode, Watcher as _};

use crate::repo::Repo;
use crate::services::watch::{Classifier, RepoEvent, RepoWatcher};

impl RepoWatcher {
    /// `on_event` is called from the watcher's thread for every OS event (often several per
    /// millisecond): the receiver coalesces.
    pub fn new(
        repo: &Repo,
        on_event: impl Fn(RepoEvent) + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let on_event = std::sync::Arc::new(on_event);
        let mut dirs = vec![repo.work_dir.clone()];
        for git_dir in [&repo.git_dir, &repo.common_dir] {
            if !git_dir.starts_with(&repo.work_dir) && !dirs.contains(git_dir) {
                dirs.push(git_dir.clone());
            }
        }
        let mut watchers = Vec::new();
        for dir in dirs {
            let classifier = Classifier::new(repo);
            let on_event = on_event.clone();
            let mut watcher =
                notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                    let event = match event {
                        Ok(event) if event.need_rescan() => RepoEvent::Rescan,
                        Ok(event) if matches!(event.kind, EventKind::Access(_)) => return,
                        Ok(event) => match classifier.classify(&event.paths) {
                            Some(event) => event,
                            None => return,
                        },
                        Err(_) => RepoEvent::Rescan,
                    };
                    on_event(event);
                })
                .map_err(io::Error::other)?;
            watcher
                .watch(&dir, RecursiveMode::Recursive)
                .map_err(io::Error::other)?;
            watchers.push(watcher);
        }
        Ok(Self {
            _watchers: watchers,
        })
    }
}
