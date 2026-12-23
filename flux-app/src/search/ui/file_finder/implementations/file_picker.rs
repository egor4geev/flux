use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flux_search::{PathMatch, PathMatcher, walk_files};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::prelude::*;
use gpui::{AnyElement, AppContext, Context, DismissEvent, SharedString, WeakEntity, Window, div};

use crate::base::picker::{Picker, PickerDelegate, picker_heading};
use crate::base::theme::Theme;
use crate::i18n::tr;
use crate::search::model::file_finder::{FileQuery, FileRow, FileRows};
use crate::search::ui::file_finder::{FileFinder, PathRow, ProjectFiles, file_row, footer_text};
use crate::workspace::Workspace;

/// Redraws on nucleo signals happen at most once per frame.
const REFRESH_INTERVAL: Duration = Duration::from_millis(16);

impl FileFinder {
    /// Immediately starts walking the project in the background.
    pub(in crate::search::ui::file_finder) fn new(
        project: ProjectFiles,
        workspace: WeakEntity<Workspace>,
        cx: &mut Context<Picker<Self>>,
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
                    picker.delegate.matcher.tick();
                    cx.notify();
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
            let (root, cancel) = (project.root.clone(), cancel.clone());
            let recent: HashSet<String> = project.recent.iter().map(|path| slashed(path)).collect();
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
                    picker.delegate.walk = Some(summary);
                    picker.delegate.listing = Some(paths);
                    picker.delegate.matcher.tick();
                    cx.notify();
                })
                .ok();
        });

        Self {
            project,
            workspace,
            query: FileQuery::default(),
            matcher,
            listing: None,
            walk: None,
            cancel,
            _tasks: [refresh, walk],
        }
    }

    fn rows(&self) -> FileRows {
        if !self.query.path.is_empty() {
            return FileRows {
                recent: 0,
                files: self.matcher.match_count(),
            };
        }
        FileRows {
            recent: self.project.recent.len(),
            files: match &self.listing {
                Some(listing) => listing.len(),
                None => self.matcher.match_count(),
            },
        }
    }

    /// The path of row `index` inside the project, `/`-separated, with its matched characters;
    /// `None` — a heading.
    fn found(&mut self, index: usize) -> Option<PathMatch> {
        let plain = |path: Arc<str>| PathMatch {
            path,
            positions: Vec::new(),
        };
        match self.rows().at(index)? {
            FileRow::Recent(index) => {
                let path = self.project.recent.get(index)?;
                Some(plain(slashed(path).into()))
            }
            FileRow::File(index) => match &self.listing {
                Some(listing) if self.query.path.is_empty() => {
                    listing.get(index).cloned().map(plain)
                }
                _ => self.matcher.get(index),
            },
            FileRow::RecentHeading | FileRow::FilesHeading => None,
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

impl Drop for FileFinder {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl PickerDelegate for FileFinder {
    fn placeholder(&self) -> SharedString {
        tr("Search files by name…").into()
    }

    fn match_count(&self) -> usize {
        self.rows().count()
    }

    fn selectable(&self, index: usize) -> bool {
        matches!(
            self.rows().at(index),
            Some(FileRow::Recent(_) | FileRow::File(_))
        )
    }

    fn loading(&self) -> bool {
        self.walk.is_none()
    }

    fn update_matches(&mut self, query: &str, _: &mut Window, cx: &mut Context<Picker<Self>>) {
        self.query = FileQuery::parse(query);
        self.matcher.set_query(&self.query.path);
        self.matcher.tick();
        cx.notify();
    }

    fn confirm(&mut self, index: usize, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(found) = self.found(index) else {
            return;
        };
        // The finder's paths are `/`-separated: joined in the system's separators.
        let path = flux_platform::join_slashed(&self.project.root, &found.path);
        let location = self.query.location(path.clone());
        cx.emit(DismissEvent);
        self.workspace
            .update(cx, |workspace, cx| match location {
                Some(location) => workspace.open_location(location, true, window, cx),
                None => workspace.open_files(vec![path], window, cx),
            })
            .ok();
    }

    fn render_match(
        &mut self,
        index: usize,
        _selected: bool,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let heading = match self.rows().at(index) {
            Some(FileRow::RecentHeading) => Some(tr("Recent")),
            Some(FileRow::FilesHeading) => Some(tr("Project files")),
            _ => None,
        };
        if let Some(heading) = heading {
            return picker_heading(heading, ui);
        }
        let Some(found) = self.found(index) else {
            return div().into_any_element();
        };
        let path = Path::new(&*found.path);
        let absolute = flux_platform::join_slashed(&self.project.root, &found.path);
        let status = self.project.git.read(cx).status_of(&absolute);
        let open = self.project.open.contains(path);
        let row = match found.positions.is_empty() {
            true => PathRow::plain(&found.path),
            false => PathRow::new(&found),
        };
        let width = self.width().min(f32::from(window.viewport_size().width));
        file_row(row, open, status, width, ui)
    }

    fn render_footer(&self, _: &mut Window, _: &mut Context<Picker<Self>>) -> Option<AnyElement> {
        let total = self.matcher.item_count();
        let truncated = self.walk.is_some_and(|walk| walk.truncated);
        let mut footer = footer_text(
            match self.query.path.is_empty() {
                true => total,
                false => self.matcher.match_count(),
            },
            total,
            truncated,
        );
        if self.walk.is_none() {
            footer.push_str(" · ");
            footer.push_str(tr("indexing…"));
        }
        Some(footer.into_any_element())
    }

    fn empty_message(&self) -> SharedString {
        match self.matcher.item_count() {
            0 => tr("No files in the project yet").into(),
            _ => tr("No matching files").into(),
        }
    }

    fn empty_detail(&self) -> SharedString {
        match self.matcher.item_count() {
            0 => SharedString::default(),
            _ => tr("Files that Git ignores are not listed here.").into(),
        }
    }
}
