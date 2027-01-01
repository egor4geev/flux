use std::path::{Path, PathBuf};

use flux_core::Document;
use gpui::{App, Context, Entity, PathPromptOptions, Subscription, Window, prelude::*};

use super::enums::source::Source;
use super::structs::open_error::OpenError;
use super::{
    Location, Open, Tab, TabItem, Workspace, canonical, file_name, is_modified, owned_editor,
    read_document, restore_focus,
};
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::editor::Editor;
use crate::i18n::{tr, trf};
use crate::media::image_view::{self, ImageSource, ImageView, ImageViewEvent};

impl Workspace {
    pub(crate) fn observe_projects(cx: &mut App) {
        cx.observe_new(|workspace: &mut Self, _, cx| {
            let mut last = workspace.root().map(Path::to_owned);
            Self::project_metrics(last.as_deref(), cx);
            cx.observe_self(move |workspace, cx| {
                let root = workspace.root();
                if last.as_deref() != root {
                    last = root.map(Path::to_owned);
                    Self::project_metrics(root, cx);
                }
            })
            .detach();
        })
        .detach();
    }
    fn project_metrics(root: Option<&Path>, cx: &App) {
        use flux_base::telemetry::{self, EnvironmentUpdate, Metric, ProjectFilesBucket::*};
        let Some(root) = root else { return };
        if telemetry::status(cx).mode != telemetry::TelemetryMode::Active {
            return;
        }
        telemetry::record_milestone(Metric::FirstProjectOpened);
        let root = root.to_owned();
        cx.background_executor()
            .spawn(async move {
                use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
                let count = AtomicUsize::new(0);
                let cancel = AtomicBool::new(false);
                let summary = flux_search::walk_files(&root, &cancel, |_| {
                    if count.fetch_add(1, Ordering::Relaxed) >= 50000 {
                        cancel.store(true, Ordering::Relaxed)
                    }
                });
                let bucket = match summary.files {
                    0..=99 => Lt100,
                    100..=999 => N100To1K,
                    1000..=9999 => N1KTo10K,
                    10000..=50000 => N10KTo50K,
                    _ => Gt50K,
                };
                telemetry::update_environment(EnvironmentUpdate {
                    project_files_bucket: Some(bucket),
                    ..Default::default()
                });
            })
            .detach();
    }

    // --- Opening ---

    /// cmd-o: files open in tabs; a chosen directory is a project to open ([`Self::open_project`]),
    /// and the files go with it.
    pub(super) fn open(&mut self, _: &Open, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            this.update_in(cx, |this, window, cx| {
                let (dirs, files): (Vec<_>, Vec<_>) = paths.into_iter().partition(|p| p.is_dir());
                match dirs.into_iter().last() {
                    Some(dir) => this.open_project(dir, files, window, cx),
                    None => this.open_paths(files, Source::Dialog, window, cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Opens files (as from cmd-o): those already open are just activated.
    pub fn open_files(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_paths(paths, Source::Dialog, window, cx);
    }

    /// Opens a file (or activates its tab) and selects a location in it. With `focus == false`,
    /// focus stays where it was (for example, in the search results panel).
    pub fn open_location(
        &mut self,
        location: Location,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = location.path.clone();
        self.open_and(path, focus, window, cx, move |this, cx| {
            this.select_location(&location, cx)
        });
    }

    /// Opens a file (or activates its tab). With `focus == false`, focus stays where it was (in the
    /// file tree).
    pub fn open_file(
        &mut self,
        path: PathBuf,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_and(path, focus, window, cx, |_, _| {});
    }

    // --- Pictures (part 10.2) ---

    /// A file shown as a picture rather than as text: an image file — except an SVG whose text is
    /// open in a tab (the user is editing it; Preview in its bar shows the picture).
    pub(super) fn shows_as_image(&self, path: &Path, cx: &App) -> bool {
        if !image_view::is_image(path) || path.is_dir() {
            return false;
        }
        !(image_view::is_svg(path) && self.text_tab_of(path, cx).is_some())
    }

    /// The editor of a file, if it has a tab.
    pub(super) fn text_tab_of(&self, path: &Path, cx: &App) -> Option<Entity<Editor>> {
        let index = self.index_of_text(path, cx)?;
        self.tabs[index].item.editor().cloned()
    }

    /// Shows a picture in its tab: the tab it already has comes forward (the same file, the same
    /// picture of a chat), otherwise a new one opens next to the active tab. Without `focus`, the
    /// keyboard stays where it was.
    pub(crate) fn open_image(
        &mut self,
        source: ImageSource,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = match source {
            ImageSource::File(path) => ImageSource::File(canonical(&path)),
            source => source,
        };
        let keep_focus = window.focused(cx).filter(|_| !focus);
        let found = self.tabs.iter().position(|tab| {
            tab.item
                .image()
                .is_some_and(|view| view.read(cx).source() == &source)
        });
        match found {
            Some(index) => self.activate(index, window, cx),
            None => {
                let view = cx.new(|cx| ImageView::new(source, cx));
                let subscriptions = self.image_tab_subscriptions(&view, window, cx);
                self.insert_tab(TabItem::Image(view), subscriptions, None, window, cx);
            }
        }
        restore_focus(keep_focus, window);
    }

    pub(super) fn image_tab_subscriptions(
        &mut self,
        view: &Entity<ImageView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.subscribe_in(
                view,
                window,
                |this, _, event: &ImageViewEvent, window, cx| match event {
                    ImageViewEvent::EditAsText(path) => this.open_text(path.clone(), window, cx),
                },
            ),
            cx.observe(view, |_, _, cx| cx.notify()),
        ]
    }

    /// An SVG file as text: its editor tab, opened or brought forward.
    pub(super) fn open_text(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.activate_path(&path, window, cx) {
            return;
        }
        self.loading += 1;
        let read = cx
            .background_executor()
            .spawn(async move { read_document(path) });
        cx.spawn_in(window, async move |this, cx| {
            let result = read.await;
            this.update_in(cx, |this, window, cx| {
                this.loading -= 1;
                this.finish_open(vec![result], Source::Dialog, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// An SVG's picture shows the text being edited in its tab, unsaved changes included.
    pub(super) fn sync_svg_text(&self, view: &Entity<ImageView>, cx: &mut Context<Self>) {
        let Some(path) = view.read(cx).path().filter(|path| image_view::is_svg(path)) else {
            return;
        };
        let text = self
            .text_tab_of(path, cx)
            .filter(|editor| is_modified(editor, cx))
            .map(|editor| editor.read(cx).document().text().to_string());
        view.update(cx, |view, cx| view.set_text(text, cx));
    }

    /// The active tab is a Claude chat: what Claude opens shouldn't cover it (part 10.2).
    pub(crate) fn chat_in_front(&self) -> bool {
        matches!(self.active_item(), Some(TabItem::Agent(_)))
    }

    /// Opens a file in a tab right behind the active one without bringing it forward (Claude's
    /// `open_file` while its chat is the active tab — the chat stays in sight): its editor gets
    /// `then` (a selection); a tab the file already has stays where it is; a picture opens in its
    /// tab the same way.
    pub(crate) fn open_behind(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&Entity<Editor>, &mut App) + 'static,
    ) {
        if self.shows_as_image(&path, cx) {
            let source = ImageSource::File(canonical(&path));
            let open = self.tabs.iter().any(|tab| {
                tab.item
                    .image()
                    .is_some_and(|view| view.read(cx).source() == &source)
            });
            if !open {
                let view = cx.new(|cx| ImageView::new(source, cx));
                let subscriptions = self.image_tab_subscriptions(&view, window, cx);
                self.insert_behind(TabItem::Image(view), subscriptions, cx);
            }
            return;
        }
        if let Some(editor) = self.text_tab_of(&path, cx) {
            return then(&editor, cx);
        }
        self.loading += 1;
        let read = cx
            .background_executor()
            .spawn(async move { read_document(path) });
        cx.spawn_in(window, async move |this, cx| {
            let result = read.await;
            this.update_in(cx, |this, window, cx| {
                this.loading -= 1;
                match result {
                    Ok(document) => {
                        if let Some(path) = document.path()
                            && let Some(editor) = this.text_tab_of(path, cx)
                        {
                            return then(&editor, cx);
                        }
                        let editor = this.new_editor(document, window, cx);
                        then(&editor, cx);
                        let subscriptions = this.editor_tab_subscriptions(&editor, cx);
                        this.insert_behind(TabItem::Editor(editor), subscriptions, cx);
                    }
                    Err(error) => this.report_dialog(vec![error], cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// A tab right after the active one; the active one stays active.
    fn insert_behind(
        &mut self,
        item: TabItem,
        subscriptions: Vec<Subscription>,
        cx: &mut Context<Self>,
    ) {
        let (index, area) = self.opening_place(&item);
        self.tabs.insert(
            index,
            Tab {
                item,
                area,
                pinned: false,
                _subscriptions: subscriptions,
            },
        );
        self.pins_first(None);
        cx.notify();
    }

    /// Opens or activates a file, then calls `then` with it in the active tab. Without `focus`,
    /// focus returns to where it was before opening.
    pub(crate) fn open_and(
        &mut self,
        path: PathBuf,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        if self.shows_as_image(&path, cx) {
            return self.open_image(ImageSource::File(path), focus, window, cx);
        }
        let keep_focus = window.focused(cx).filter(|_| !focus);
        if self.activate_path(&path, window, cx) {
            then(self, cx);
            return restore_focus(keep_focus, window);
        }
        self.loading += 1;
        let read = cx.background_executor().spawn({
            let path = path.clone();
            async move { read_document(path) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = read.await;
            this.update_in(cx, |this, window, cx| {
                this.loading -= 1;
                this.finish_open(vec![result], Source::Dialog, window, cx);
                if this.activate_path(&path, window, cx) {
                    then(this, cx);
                    restore_focus(keep_focus, window);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Selects a location in the active editor.
    pub(super) fn select_location(&mut self, location: &Location, cx: &mut Context<Self>) {
        if let Some(editor) = self.active_editor() {
            editor.update(cx, |editor, cx| {
                let start = editor.position(location.line, location.start);
                let end = editor.position(location.line, location.end);
                editor.select_range(start..end, cx);
            });
        }
    }

    /// Opens files in tabs, in order. Those already open are just activated; the rest are read in
    /// the background so that a large file does not block the window.
    pub(super) fn open_paths(
        &mut self,
        paths: Vec<PathBuf>,
        source: Source,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (images, paths): (Vec<PathBuf>, Vec<PathBuf>) = paths
            .into_iter()
            .partition(|path| self.shows_as_image(path, cx));
        for path in images {
            self.open_image(ImageSource::File(path), true, window, cx);
        }
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .filter(|path| !self.activate_path(path, window, cx))
            .collect();
        if paths.is_empty() {
            return self.finish_open(Vec::new(), source, window, cx);
        }
        self.loading += 1;
        let read = cx
            .background_executor()
            .spawn(async move { paths.into_iter().map(read_document).collect::<Vec<_>>() });
        cx.spawn_in(window, async move |this, cx| {
            let results = read.await;
            this.update_in(cx, |this, window, cx| {
                this.loading -= 1;
                this.finish_open(results, source, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// The tab of a file, if it is open: its text or, without it, its picture.
    pub(super) fn index_of_path(&self, path: &Path, cx: &App) -> Option<usize> {
        self.index_of_text(path, cx).or_else(|| {
            let target = canonical(path);
            self.tabs.iter().position(|tab| {
                let picture = tab.item.image().and_then(|view| view.read(cx).path());
                picture == Some(target.as_path())
            })
        })
    }

    /// The tab of a file's text, if it is open (compared by canonical paths).
    pub(super) fn index_of_text(&self, path: &Path, cx: &App) -> Option<usize> {
        let target = canonical(path);
        self.tabs.iter().position(|tab| {
            let editor = tab.item.editor();
            let path = editor.and_then(|editor| editor.read(cx).document().path());
            path.is_some_and(|path| canonical(path) == target)
        })
    }

    /// If the file's text is already open, activates its tab, whatever area it is in. An SVG's picture
    /// doesn't count: its text is wanted.
    fn activate_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(index) = self.index_of_text(path, cx) {
            self.activate(index, window, cx);
            return true;
        }
        let target = canonical(path);
        // The working copy of a diff, opened without a tab: it gets its own tab, the same editor.
        let owned = self.tabs.iter().find_map(|tab| {
            let view = tab.item.diff()?;
            let editor = owned_editor(view, cx)?;
            let path = editor.read(cx).document().path().map(canonical)?;
            (path == target).then(|| (view.clone(), editor))
        });
        if let Some((view, editor)) = owned {
            view.update(cx, |view, _| view.set_owns_working(false));
            self.add_editor_tab(editor, window, cx);
            return true;
        }
        false
    }

    pub(super) fn finish_open(
        &mut self,
        results: Vec<Result<Document, OpenError>>,
        source: Source,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut errors = Vec::new();
        for result in results {
            match result {
                Ok(document) => self.add_or_activate(document, window, cx),
                Err(error) => errors.push(error),
            }
        }
        match source {
            Source::CommandLine => self.report_startup(errors),
            Source::Dialog => self.report_dialog(errors, cx),
        }
    }

    /// The file may have been chosen twice while it was being read; in that case we activate the
    /// tab that is already open.
    fn add_or_activate(&mut self, document: Document, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = document.path()
            && self.activate_path(path, window, cx)
        {
            return;
        }
        self.add_document(document, window, cx);
    }

    /// Command-line errors go to stderr; if nothing was opened, the start screen remains.
    fn report_startup(&mut self, errors: Vec<OpenError>) {
        for error in errors {
            eprintln!("flux: {}: {}", error.path.display(), error.reason);
        }
    }

    pub(super) fn report_dialog(&mut self, errors: Vec<OpenError>, cx: &mut Context<Self>) {
        if errors.is_empty() {
            return;
        }
        for error in errors {
            let notification =
                Notification::error(trf("Cannot open {0}", &[&file_name(&error.path)]))
                    .body(tr(&error.reason).to_string())
                    .group(NotificationGroup::Files);
            self.notify(notification, cx);
        }
    }

    /// The pictures in the window's tabs, those of the diffs too.
    pub(crate) fn image_views(&self, cx: &App) -> Vec<Entity<ImageView>> {
        let mut views: Vec<_> = self
            .tabs
            .iter()
            .filter_map(|tab| tab.item.image().cloned())
            .collect();
        for diff in self.tabs.iter().filter_map(|tab| tab.item.diff()) {
            views.extend(diff.read(cx).image_views().cloned());
        }
        views
    }
}
