use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flux_search::{PathMatch, PathMatcher, walk_files};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{AppContext, Context, Entity};

use crate::base::picker::Picker;
use crate::git::GitStore;
use crate::search::model::file_finder::FileRow;
use crate::search::ui::file_finder::{FileFinder, ProjectFiles};

/// Redraws on nucleo signals happen at most once per frame.
const REFRESH_INTERVAL: Duration = Duration::from_millis(16);

impl ProjectFiles {
    /// Immediately starts walking the project in the background.
    pub(in crate::search::ui::file_finder) fn new(
        root: PathBuf,
        recent: Vec<PathBuf>,
        open: HashSet<PathBuf>,
        git: Entity<GitStore>,
        cx: &mut Context<Picker<FileFinder>>,
    ) -> Self {
        // nucleo calls `notify` from its own threads for every added path and every computed
        // result; each call goes into a channel, and the UI task coalesces them.
        let (notify, mut signals) = mpsc::unbounded::<()>();
        let matcher = PathMatcher::new(Arc::new(move || {
            notify.unbounded_send(()).ok();
        }));
        let refresh = cx.spawn(async move |picker, cx| {
            while signals.next().await.is_some() {
                while signals.try_recv().is_ok() {}
                let refreshed = picker.update(cx, |picker, cx| {
                    if let Some(project) = &mut picker.delegate.project {
                        project.matcher.tick();
                        cx.notify();
                    }
                });
                if refreshed.is_err() {
                    break;
                }
                cx.background_executor().timer(REFRESH_INTERVAL).await;
            }
        });

        let cancel = Arc::new(AtomicBool::new(false));
        let injector = matcher.injector();
        let walking = cx.background_spawn({
            let (root, cancel) = (root.clone(), cancel.clone());
            let recent: HashSet<String> = recent.iter().map(|path| slashed(path)).collect();
            // The injector lives until the walk ends: while it is alive, `is_running` considers the
            // list to be still growing.
            async move {
                let paths = Mutex::new(Vec::<Arc<str>>::new());
                let summary = walk_files(&root, &cancel, |path| {
                    injector.push(path);
                    let path = slashed(path);
                    if !recent.contains(&path) {
                        let mut paths = paths.lock().unwrap_or_else(|e| e.into_inner());
                        paths.push(path.into());
                    }
                });
                let mut paths = paths.into_inner().unwrap_or_else(|e| e.into_inner());
                paths.sort_unstable();
                (summary, paths)
            }
        });
        let walk = cx.spawn(async move |picker, cx| {
            let (summary, paths) = walking.await;
            picker
                .update(cx, |picker, cx| {
                    if let Some(project) = &mut picker.delegate.project {
                        project.walk = Some(summary);
                        project.listing = Some(paths);
                        project.matcher.tick();
                        cx.notify();
                    }
                })
                .ok();
        });

        Self {
            root,
            recent,
            open,
            git,
            matcher,
            listing: None,
            walk: None,
            cancel,
            _tasks: [refresh, walk],
        }
    }

    pub(in crate::search::ui::file_finder) fn found(
        &mut self,
        row: FileRow,
        empty: bool,
    ) -> Option<PathMatch> {
        let plain = |path: Arc<str>| PathMatch {
            path,
            positions: Vec::new(),
        };
        match row {
            FileRow::Recent(index) => {
                let path = self.recent.get(index)?;
                Some(plain(slashed(path).into()))
            }
            FileRow::File(index) => match &self.listing {
                Some(listing) if empty => listing.get(index).cloned().map(plain),
                _ => self.matcher.get(index),
            },
            _ => None,
        }
    }
}

/// A path of the project as the finder keeps it: `/`-separated on every system.
fn slashed(path: &Path) -> String {
    let path = path.to_string_lossy();
    match cfg!(windows) {
        true => path.replace('\\', "/"),
        false => path.into_owned(),
    }
}

impl Drop for ProjectFiles {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
