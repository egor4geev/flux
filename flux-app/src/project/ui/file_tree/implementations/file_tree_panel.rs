use std::collections::{BTreeSet, HashMap};
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flux_fs::tree::{FileTree, Row};
use flux_fs::{
    DirEntry, EntryKind, FsChange, Watcher, copy_into, create_dir, create_file, list_dir,
    move_into, remap, rename, trash,
};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, ClickEvent, ClipboardItem, Context, DismissEvent, DragMoveEvent,
    Entity, EventEmitter, ExternalPaths, FocusHandle, Focusable, MouseButton, MouseDownEvent,
    Pixels, Point, Render, ScrollStrategy, Task, UniformListScrollHandle, Window, deferred, div,
    px, relative, uniform_list,
};

use crate::base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use crate::base::context_menu::ContextMenu;
use crate::base::dialog::Dialog;
use crate::base::icons::{IconName, file_icon, folder_icon, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::motion::{self, TransitionExt};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::project::api::FileTreeEvent;
use crate::project::ui::file_tree::{
    Cancel, CancelEdit, Clipboard, Collapse, CollapseAll, ConfirmEdit, Copy, CopyPath,
    CopyRelativePath, Cut, DraggedEntry, Duplicate, Edit, EditTarget, Expand, FileTreePanel, Glow,
    MUTED_ICON_ALPHA, Menu, MoveToTrash, NAME_GAP, NewFile, NewFolder, Open, OpenKeepFocus, Paste,
    ROW_GROUP, ROW_HEIGHT, ROW_INSET, ROW_PADDING, Reflow, Rename, RevealInFinder, SelectFirst,
    SelectLast, SelectNext, SelectNextPage, SelectPrevious, SelectPreviousPage, ShowContextMenu,
    can_drop_into, check_name, children_rows, display_name, drop_band, drop_dir, drop_overlay,
    files_drag_exit, files_drop_dir, folder_icon_turning, name_offset, paste_source, reflow_style,
    relative_path, row_body, row_shell, stem_range,
};

/// Title bar: the project label and icon buttons.
const HEADER_HEIGHT: f32 = 40.;

pub(in crate::project::ui::file_tree) const TEXT_SIZE: f32 = 13.;

/// Watcher event coalescing: after the first event, wait for the rest to arrive.
const WATCH_DELAY: Duration = Duration::from_millis(80);

/// PageUp/PageDown while the list height is unknown.
const DEFAULT_PAGE_ROWS: usize = 20;

/// A row that has just arrived glows in the accent color and fades out on this curve: it holds a
/// moment, then goes.
pub(in crate::project::ui::file_tree) const GLOW: motion::Curve =
    motion::Curve::eased(Duration::from_millis(1100), motion::Easing::InOutCubic);

/// The accent's alpha at the start of the glow.
const GLOW_ALPHA: f32 = 0.42;

/// An arrival's row shows once its directory is re-read; if it takes longer than this, no glow.
const GLOW_WAIT: Duration = Duration::from_secs(2);

/// A coming row looks this many rows down for the rows sliding away to make room for it.
const COVER_SCAN: usize = 64;

impl EventEmitter<FileTreeEvent> for FileTreePanel {}

impl FileTreePanel {
    /// Panel for the project at `root` (a canonical path): reads the root right away and starts
    /// watching for changes on disk.
    pub fn new(
        root: PathBuf,
        width: ui::LeftIslandWidth,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let watch_task = Self::watch(root.clone(), cx);
        let mut panel = Self {
            tree: FileTree::new(root.clone()),
            root,
            rows: Vec::new(),
            selected: None,
            reveal_target: None,
            focus_handle: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            width,
            reads: HashMap::new(),
            next_read: 0,
            edit: None,
            clipboard: None,
            spent_cut: None,
            menu: None,
            drop_target: None,
            drop_fade: None,
            disclosure: motion::Disclosure::default(),
            glow: None,
            glow_tick: false,
            reflow: Reflow::default(),
            renamed: Vec::new(),
            revealing: false,
            resizing: false,
            _watcher: None,
            _watch_task: watch_task,
            git: None,
            _git_subscription: None,
            plugins: None,
        };
        panel.changed(cx);
        panel
    }

    /// Git of the project: file and directory names follow their changes.
    pub fn set_git(&mut self, git: Entity<crate::git::GitStore>, cx: &mut Context<Self>) {
        self._git_subscription = Some(cx.observe(&git, |_, _, cx| cx.notify()));
        self.git = Some(git);
        cx.notify();
    }

    /// The window's plugins: their items in the context menu.
    pub fn set_plugins(&mut self, plugins: Entity<crate::plugins::PluginStore>) {
        self.plugins = Some(plugins);
    }

    /// The active tab's file: expands the directories leading to it, selects it and scrolls to it.
    /// For a file outside the project root, the selection is cleared.
    pub fn reveal(&mut self, path: &Path, cx: &mut Context<Self>) {
        if path == self.root || !self.tree.reveal(path) {
            self.selected = None;
            self.reveal_target = None;
            return cx.notify();
        }
        self.reveal_target = Some(path.to_path_buf());
        // Directories the program opens simply open.
        self.revealing = true;
        self.changed(cx);
    }

    // --- Reading directories ---

    /// The tree changed: rebuild the rows, finish reading what is visible, advance the reveal,
    /// repaint.
    fn changed(&mut self, cx: &mut Context<Self>) {
        self.changed_quietly(self.revealing, cx);
    }

    /// [`FileTreePanel::changed`]; `quiet`, the rows simply change, without gliding.
    fn changed_quietly(&mut self, quiet: bool, cx: &mut Context<Self>) {
        let old = std::mem::replace(&mut self.rows, self.tree.rows());
        let renamed = std::mem::take(&mut self.renamed);
        if quiet {
            self.reflow = Reflow::default();
        } else {
            let (near, reach) = self.near_rows();
            self.reflow
                .rows_changed(&old, &self.rows, &renamed, near, reach);
        }
        let rows = &self.rows;
        self.disclosure.rows_changed(|dir| children_rows(rows, dir));
        self.place_glow();
        for (dir, ignored) in self.tree.pending_loads() {
            if !self.reads.contains_key(&dir) {
                self.read(dir, ignored, cx);
            }
        }
        self.finish_reveal();
        cx.notify();
    }

    /// The rows in sight, with a margin as far as a row glides from (`reach`, in rows): the rows
    /// the motion of a change is for.
    fn near_rows(&self) -> (Range<usize>, f32) {
        let page = self.page_rows() + 2;
        let top = -f32::from(self.scroll.0.borrow().base_handle.offset().y) / ROW_HEIGHT;
        let top = top.max(0.) as usize;
        (top.saturating_sub(page)..top + 2 * page, page as f32)
    }

    /// Re-reads directories after the panel's own operations and after changes on disk.
    fn reread(&mut self, dirs: impl IntoIterator<Item = PathBuf>, cx: &mut Context<Self>) {
        for dir in dirs {
            let ignored = self.tree.is_ignored(&dir);
            self.read(dir, ignored, cx);
        }
    }

    /// Reads a directory in the background. A new request for the same directory makes the previous
    /// one stale.
    fn read(&mut self, dir: PathBuf, ignored: bool, cx: &mut Context<Self>) {
        self.next_read += 1;
        let id = self.next_read;
        self.reads.insert(dir.clone(), id);
        let listing = cx.background_spawn({
            let (root, dir) = (self.root.clone(), dir.clone());
            async move { list_dir(&root, &dir, ignored) }
        });
        cx.spawn(async move |this, cx| {
            let result = listing.await;
            this.update(cx, |this, cx| this.finish_read(dir, id, result, cx))
                .ok();
        })
        .detach();
    }

    fn finish_read(
        &mut self,
        dir: PathBuf,
        id: u64,
        result: io::Result<Vec<DirEntry>>,
        cx: &mut Context<Self>,
    ) {
        if self.reads.get(&dir) != Some(&id) {
            return;
        }
        self.reads.remove(&dir);
        let entries = match result {
            Ok(entries) => entries,
            // The directory was deleted: its parent is re-read on the same event.
            Err(err) if err.kind() == io::ErrorKind::NotFound && dir != self.root => {
                self.tree.remove(&dir);
                return self.changed(cx);
            }
            // If the re-read fails, the previous listing stays.
            Err(_) if self.tree.is_loaded(&dir) => return self.changed(cx),
            Err(err) => {
                cx.emit(FileTreeEvent::Error {
                    title: trf("Cannot read {0}", &[&display_name(&dir)]).into(),
                    body: err.to_string().into(),
                });
                Vec::new()
            }
        };
        let stale = self.tree.set_listing(&dir, entries);
        self.reread(stale, cx);
        self.changed(cx);
    }

    /// Selects `reveal_target` once its row has appeared; if everything has been read and there is
    /// still no row, the target is cleared.
    fn finish_reveal(&mut self) {
        let Some(target) = &self.reveal_target else {
            self.revealing = false;
            return;
        };
        if let Some(index) = self.row_index(target) {
            self.selected = Some(target.clone());
            let index = self.list_index(index);
            self.scroll.scroll_to_item(index, ScrollStrategy::Center);
            self.reveal_target = None;
        } else if self.reads.is_empty() {
            self.reveal_target = None;
        }
        self.revealing &= self.reveal_target.is_some();
    }

    /// Selects `path` as soon as the directories leading to it have been read; its row glows (it
    /// has just arrived: created, renamed, moved, copied).
    fn select_when_shown(&mut self, path: PathBuf) {
        self.tree.reveal(&path);
        self.revealing = false;
        self.glow = motion::enabled().then(|| Glow {
            path: path.clone(),
            asked: Instant::now(),
            since: None,
        });
        self.reveal_target = Some(path);
        self.place_glow();
    }

    /// The glow starts when its row shows, and is forgotten once it has faded (or if the row
    /// doesn't show in time).
    fn place_glow(&mut self) {
        let Some(glow) = &mut self.glow else {
            return;
        };
        match glow.since {
            Some(since) if !motion::running(since, GLOW) => self.glow = None,
            Some(_) => {}
            None if self.rows.iter().any(|row| row.path == glow.path) => {
                glow.since = Some(Instant::now())
            }
            None if glow.asked.elapsed() > GLOW_WAIT => self.glow = None,
            None => {}
        }
    }

    /// Watching the root: events are coalesced into a batch and turned into a re-read plan.
    fn watch(root: PathBuf, cx: &mut Context<Self>) -> Task<()> {
        let (sender, mut changes) = mpsc::unbounded::<FsChange>();
        let started = cx.background_spawn(async move {
            Watcher::new(&root, move |change| {
                sender.unbounded_send(change).ok();
            })
        });
        cx.spawn(async move |this, cx| {
            let watcher = match started.await {
                Ok(watcher) => watcher,
                Err(err) => {
                    let event = FileTreeEvent::Error {
                        title: tr("Not watching the project for changes").into(),
                        body: err.to_string().into(),
                    };
                    this.update(cx, |_, cx| cx.emit(event)).ok();
                    return;
                }
            };
            if this
                .update(cx, |this, _| this._watcher = Some(watcher))
                .is_err()
            {
                return;
            }
            while let Some(first) = changes.next().await {
                cx.background_executor().timer(WATCH_DELAY).await;
                let mut batch = vec![first];
                while let Ok(change) = changes.try_recv() {
                    batch.push(change);
                }
                let refreshed = this.update(cx, |this, cx| {
                    let plan = this.tree.refresh_plan(&batch);
                    this.reread(plan, cx);
                    let mut paths = Vec::new();
                    let mut rescan = false;
                    for change in &batch {
                        match change {
                            FsChange::Paths(changed) => paths.extend(changed.iter().cloned()),
                            FsChange::Rescan => rescan = true,
                        }
                    }
                    cx.emit(FileTreeEvent::DiskChanged((!rescan).then_some(paths)));
                });
                if refreshed.is_err() {
                    break;
                }
            }
        })
    }

    // --- Selection and navigation ---

    fn row_index(&self, path: &Path) -> Option<usize> {
        self.rows.iter().position(|row| row.path == path)
    }

    fn selected_index(&self) -> Option<usize> {
        self.selected
            .as_deref()
            .and_then(|path| self.row_index(path))
    }

    /// The new-file field row: its position in the list, nesting depth and kind.
    fn new_entry_slot(&self) -> Option<(usize, usize, EntryKind)> {
        let Some(Edit {
            target: EditTarget::New { dir, kind },
            ..
        }) = &self.edit
        else {
            return None;
        };
        if *dir == self.root {
            return Some((0, 0, *kind));
        }
        let index = self.row_index(dir)?;
        Some((index + 1, self.rows[index].depth + 1, *kind))
    }

    /// List index for a tree row: the new-file field shifts the rows after it.
    fn list_index(&self, row: usize) -> usize {
        match self.new_entry_slot() {
            Some((at, ..)) if row >= at => row + 1,
            _ => row,
        }
    }

    fn select_row(&mut self, index: usize, strategy: ScrollStrategy, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        self.selected = Some(row.path.clone());
        self.reveal_target = None;
        self.scroll.scroll_to_item(self.list_index(index), strategy);
        cx.notify();
    }

    /// Rows per page, based on the list height in the previous frame.
    fn page_rows(&self) -> usize {
        let height = f32::from(self.scroll.0.borrow().base_handle.bounds().size.height);
        if height <= 0. {
            return DEFAULT_PAGE_ROWS;
        }
        ((height / ROW_HEIGHT) as usize).saturating_sub(1).max(1)
    }

    /// Scrolls by the minimum amount: down, the row ends up at the bottom edge; up, at the top
    /// edge.
    fn move_selection(
        &mut self,
        to: impl FnOnce(Option<usize>, usize) -> usize,
        cx: &mut Context<Self>,
    ) {
        if self.rows.is_empty() {
            return;
        }
        let current = self.selected_index();
        let index = to(current, self.rows.len()).min(self.rows.len() - 1);
        let strategy = match current {
            Some(current) if index < current => ScrollStrategy::Top,
            _ => ScrollStrategy::Bottom,
        };
        self.select_row(index, strategy, cx);
    }

    /// → : expands a collapsed directory; on an expanded one, moves to the first child.
    fn expand(&mut self, _: &Expand, _: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected_index() else {
            return;
        };
        let row = &self.rows[index];
        if row.kind != EntryKind::Dir {
            return;
        }
        if !row.expanded {
            let path = row.path.clone();
            self.tree.expand(&path);
            self.disclosure.toggled(path, true);
            return self.changed(cx);
        }
        if self
            .rows
            .get(index + 1)
            .is_some_and(|next| next.depth > row.depth)
        {
            self.select_row(index + 1, ScrollStrategy::Bottom, cx);
        }
    }

    /// ← : collapses an expanded directory; otherwise moves to the parent.
    fn collapse(&mut self, _: &Collapse, _: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected_index() else {
            return;
        };
        let row = &self.rows[index];
        if row.kind == EntryKind::Dir && row.expanded {
            let path = row.path.clone();
            self.tree.collapse(&path);
            self.disclosure.toggled(path, false);
            return self.changed(cx);
        }
        let parent = row.path.parent().and_then(|parent| self.row_index(parent));
        if let Some(parent) = parent {
            self.select_row(parent, ScrollStrategy::Top, cx);
        }
    }

    /// ↵, Space, click: expands or collapses a directory; opens a file.
    fn activate(&mut self, path: PathBuf, focus: bool, cx: &mut Context<Self>) {
        if self.tree.is_dir(&path) {
            self.tree.toggle(&path);
            let open = self.tree.is_expanded(&path);
            self.disclosure.toggled(path, open);
            self.keep_selection_visible();
            self.changed(cx);
        } else {
            cx.emit(FileTreeEvent::Open { path, focus });
        }
    }

    /// The selected row got hidden inside a collapsed directory: select the nearest visible
    /// directory above it.
    fn keep_selection_visible(&mut self) {
        let Some(selected) = &self.selected else {
            return;
        };
        let rows = self.tree.rows();
        if rows.iter().any(|row| &row.path == selected) {
            return;
        }
        self.selected = selected
            .ancestors()
            .skip(1)
            .find(|dir| rows.iter().any(|row| row.path == *dir))
            .map(Path::to_path_buf);
    }

    fn collapse_all(&mut self, _: &CollapseAll, _: &mut Window, cx: &mut Context<Self>) {
        self.tree.collapse_all();
        self.keep_selection_visible();
        self.changed_quietly(true, cx);
    }

    /// Esc: clears the "cut" state; otherwise moves focus to the editor.
    fn cancel(&mut self, _: &Cancel, _: &mut Window, cx: &mut Context<Self>) {
        if self
            .clipboard
            .as_ref()
            .is_some_and(|clipboard| clipboard.cut)
        {
            // The file stays on the system clipboard for Finder and Explorer; ⌘V here no longer
            // pastes it.
            self.spent_cut = self.clipboard.take().map(|clipboard| clipboard.item);
            return cx.notify();
        }
        cx.emit(FileTreeEvent::FocusEditor);
    }

    // --- Name editing: new file, new directory, rename ---

    fn new_entry(&mut self, kind: EntryKind, window: &mut Window, cx: &mut Context<Self>) {
        let dir = self.tree.target_dir(self.selected.as_deref());
        if dir != self.root {
            self.tree.reveal(&dir);
            self.tree.expand(&dir);
        }
        self.start_edit(EditTarget::New { dir, kind }, "", None, window, cx);
    }

    fn start_rename(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let name = display_name(&path);
        let stem = stem_range(&name, self.tree.is_dir(&path));
        self.start_edit(EditTarget::Rename { path }, &name, Some(stem), window, cx);
    }

    fn start_edit(
        &mut self,
        target: EditTarget,
        text: &str,
        select: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placeholder = match &target {
            EditTarget::New {
                kind: EntryKind::Dir,
                ..
            } => tr("Folder name"),
            EditTarget::New { .. } => tr("File name"),
            EditTarget::Rename { .. } => "",
        };
        let input = cx.new(|cx| {
            let mut input = TextInput::new(placeholder, cx).compact();
            input.set_text(text, cx);
            match select {
                Some(range) => input.select_range(range, cx),
                None => input.select_all(cx),
            }
            input
        });
        let focus = input.focus_handle(cx);
        // Nothing on disk changes without ↵: losing focus cancels.
        let subscriptions = [
            cx.on_focus_out(&focus, window, |this, _, window, cx| {
                this.cancel_edit(false, window, cx)
            }),
            cx.subscribe(&input, |this, _, _: &InputEvent, cx| {
                if let Some(edit) = &mut this.edit {
                    edit.error = None;
                }
                cx.notify();
            }),
        ];
        window.focus(&focus);
        self.edit = Some(Edit {
            target,
            input,
            error: None,
            pending: false,
            _subscriptions: subscriptions,
        });
        self.changed(cx);
        let index = match self.new_entry_slot() {
            Some((at, ..)) => Some(at),
            None => self.selected_index().map(|row| self.list_index(row)),
        };
        if let Some(index) = index {
            self.scroll.scroll_to_item(index, ScrollStrategy::Center);
        }
    }

    /// Closes the field without changing anything on disk. `refocus` returns focus to the tree
    /// (Esc); when focus is lost, it is already wherever it was moved to.
    fn cancel_edit(&mut self, refocus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit.take().is_none() {
            return;
        }
        if refocus {
            window.focus(&self.focus_handle);
        }
        self.changed(cx);
    }

    fn confirm_edit(&mut self, _: &ConfirmEdit, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = &mut self.edit else {
            return;
        };
        if edit.pending {
            return;
        }
        let name = edit.input.read(cx).text().trim().to_string();
        let target = edit.target.clone();
        if let Err(error) = check_name(&target, &name) {
            edit.error = Some(error.into());
            return cx.notify();
        }
        if let EditTarget::Rename { path } = &target
            && display_name(path) == name
        {
            return self.cancel_edit(true, window, cx);
        }
        edit.pending = true;
        let op = target.clone();
        self.run(
            move || match op {
                EditTarget::New {
                    dir,
                    kind: EntryKind::File,
                } => create_file(&dir, &name),
                EditTarget::New {
                    dir,
                    kind: EntryKind::Dir,
                } => create_dir(&dir, &name),
                EditTarget::Rename { path } => rename(&path, &name),
            },
            window,
            cx,
            |this, result, window, cx| this.finish_edit(target, result, window, cx),
        );
    }

    fn finish_edit(
        &mut self,
        target: EditTarget,
        result: io::Result<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let editing = self.edit.as_ref().is_some_and(|edit| edit.target == target);
        let path = match result {
            Ok(path) => path,
            Err(err) => {
                match &mut self.edit {
                    Some(edit) if editing => {
                        edit.pending = false;
                        edit.error = Some(err.to_string().into());
                    }
                    _ => cx.emit(FileTreeEvent::Error {
                        title: match target {
                            EditTarget::Rename { .. } => tr("Couldn't rename").into(),
                            _ => tr("Couldn't create").into(),
                        },
                        body: err.to_string().into(),
                    }),
                }
                return cx.notify();
            }
        };
        if editing {
            self.edit = None;
            window.focus(&self.focus_handle);
        }
        match target {
            EditTarget::New { dir, kind } => {
                self.reread([dir], cx);
                self.select_when_shown(path.clone());
                if kind == EntryKind::File {
                    cx.emit(FileTreeEvent::Open { path, focus: true });
                }
            }
            EditTarget::Rename { path: from } => self.moved(&from, &path, cx),
        }
        self.changed(cx);
    }

    /// `from` has moved to `to` (rename, move): the tree, the selection and the open documents
    /// follow; both directories are re-read. The same path (same name, same directory) means the
    /// operation did nothing, so only the selection changes.
    fn moved(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        if from == to {
            return self.select_when_shown(to.to_path_buf());
        }
        self.tree.rename(from, to);
        self.renamed.push((from.to_path_buf(), to.to_path_buf()));
        if let Some(clipboard) = &mut self.clipboard
            && let Some(path) = remap(&clipboard.path, from, to)
        {
            clipboard.path = path;
        }
        let dirs: BTreeSet<PathBuf> = [from.parent(), to.parent()]
            .into_iter()
            .flatten()
            .map(Path::to_path_buf)
            .collect();
        self.reread(dirs, cx);
        self.select_when_shown(to.to_path_buf());
        cx.emit(FileTreeEvent::Moved {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
        });
    }

    // --- Operations ---

    /// Runs a file operation in the background; `done` is called with the result on the UI thread.
    fn run<T: Send + 'static>(
        &mut self,
        op: impl FnOnce() -> io::Result<T> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, io::Result<T>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let task = cx.background_spawn(async move { op() });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| done(this, result, window, cx))
                .ok();
        })
        .detach();
    }

    fn move_to_trash(&mut self, _: &MoveToTrash, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        let name = display_name(&path);
        let detail = if self.tree.is_dir(&path) {
            tr("The folder and everything in it will be moved to the Trash.")
        } else {
            tr("You can restore it from the Trash.")
        };
        let answer = Dialog::warning(trf("Move “{0}” to Trash?", &[&name]))
            .message(detail)
            .danger(tr("Move to Trash"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Some(0) {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                let trashed = path.clone();
                this.run(
                    move || trash(std::slice::from_ref(&trashed)),
                    window,
                    cx,
                    move |this, result, _, cx| this.finish_trash(path, result, cx),
                );
            })
            .ok();
        })
        .detach();
    }

    fn finish_trash(&mut self, path: PathBuf, result: io::Result<()>, cx: &mut Context<Self>) {
        if let Err(err) = result {
            return cx.emit(FileTreeEvent::Error {
                title: tr("Couldn't move to Trash").into(),
                body: err.to_string().into(),
            });
        }
        // The selection moves to a neighbor: the next row, or the previous one for the last row.
        let index = self.row_index(&path);
        self.tree.remove(&path);
        if self
            .selected
            .as_ref()
            .is_some_and(|selected| selected.starts_with(&path))
        {
            let rows = self.tree.rows();
            self.selected = index
                .and_then(|index| rows.get(index.min(rows.len().saturating_sub(1))))
                .map(|row| row.path.clone());
        }
        if self
            .clipboard
            .as_ref()
            .is_some_and(|c| c.path.starts_with(&path))
        {
            self.clipboard = None;
        }
        self.reread(path.parent().map(Path::to_path_buf), cx);
        cx.emit(FileTreeEvent::Removed { paths: vec![path] });
        self.changed(cx);
    }

    /// ⌘C and ⌘X: the selected item, also on the system clipboard as a file, so Finder and
    /// Explorer paste it (Explorer moves what was cut).
    fn set_clipboard(&mut self, cut: bool, cx: &mut Context<Self>) {
        if let Some(path) = self.selected.clone() {
            let item = ClipboardItem::new_paths([path.clone()]).with_cut(cut);
            cx.write_to_clipboard(item.clone());
            self.clipboard = Some(Clipboard { path, cut, item });
            cx.notify();
        }
    }

    /// ⌘V: what was cut moves into the selected directory (for a file, into its directory); what
    /// was copied is copied there under an unused name ([`paste_source`]).
    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        let system = cx.read_from_clipboard();
        let Some((paths, cut)) = paste_source(
            self.clipboard.as_ref(),
            self.spent_cut.as_ref(),
            system.as_ref(),
        ) else {
            return;
        };
        let dir = self.tree.target_dir(self.selected.as_deref());
        // The files on the system clipboard that were cut: cleared once they have moved.
        let cut_files = system.filter(|item| cut && item.paths().is_some());
        if cut {
            // A cut is pasted once.
            if self
                .clipboard
                .as_ref()
                .is_some_and(|own| own.cut && paths == [own.path.clone()])
            {
                self.clipboard = None;
            }
            self.spent_cut = cut_files.clone();
        }
        self.paste_paths(paths, dir, cut, cut_files, window, cx);
    }

    /// Something to paste: ⌘V would paste it.
    fn can_paste(&self, cx: &App) -> bool {
        let system = cx.read_from_clipboard();
        paste_source(
            self.clipboard.as_ref(),
            self.spent_cut.as_ref(),
            system.as_ref(),
        )
        .is_some()
    }

    /// Pastes or drops `paths` into `dir`, in one background operation: moved (`cut`), or copied
    /// under unused names. The first one pasted is selected, and the first failure is reported.
    /// Once all of them have moved, the system clipboard is cleared if it still holds `cut_files`
    /// (where they came from), as Explorer does: Finder and Explorer don't offer files that are
    /// gone.
    fn paste_paths(
        &mut self,
        paths: Vec<PathBuf>,
        dir: PathBuf,
        cut: bool,
        cut_files: Option<ClipboardItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        let target = dir.clone();
        self.run(
            move || {
                let paste = |path: &PathBuf| {
                    if cut {
                        move_into(path, &dir)
                    } else {
                        copy_into(path, &dir)
                    }
                };
                Ok(paths
                    .into_iter()
                    .map(|path| {
                        let result = paste(&path);
                        (path, result)
                    })
                    .collect::<Vec<_>>())
            },
            window,
            cx,
            move |this, results, _, cx| {
                let results = results.unwrap_or_default();
                let moved = cut && results.iter().all(|(_, result)| result.is_ok());
                if let Some(item) = cut_files.filter(|_| moved)
                    && cx
                        .read_from_clipboard()
                        .is_some_and(|now| now.entries() == item.entries())
                {
                    cx.clear_clipboard();
                }
                this.finish_paste(target, cut, results, cx)
            },
        );
    }

    fn finish_paste(
        &mut self,
        dir: PathBuf,
        cut: bool,
        results: Vec<(PathBuf, io::Result<PathBuf>)>,
        cx: &mut Context<Self>,
    ) {
        let mut pasted = None;
        let mut error = None;
        for (from, result) in results {
            match result {
                Ok(to) => {
                    if cut {
                        self.moved(&from, &to, cx);
                    }
                    pasted.get_or_insert(to);
                }
                Err(err) => {
                    error.get_or_insert(err);
                }
            }
        }
        if !cut {
            self.reread([dir], cx);
        }
        if let Some(path) = pasted {
            self.select_when_shown(path);
        }
        if let Some(err) = error {
            cx.emit(FileTreeEvent::Error {
                title: if cut {
                    tr("Couldn't move").into()
                } else {
                    tr("Couldn't copy").into()
                },
                body: err.to_string().into(),
            });
        }
        self.changed(cx);
    }

    fn move_entry(
        &mut self,
        path: PathBuf,
        dir: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if path.parent() == Some(dir.as_path()) {
            return cx.notify();
        }
        let from = path.clone();
        self.run(
            move || move_into(&path, &dir),
            window,
            cx,
            move |this, result, _, cx| match result {
                Ok(to) => {
                    this.moved(&from, &to, cx);
                    this.changed(cx);
                }
                Err(err) => cx.emit(FileTreeEvent::Error {
                    title: tr("Couldn't move").into(),
                    body: err.to_string().into(),
                }),
            },
        );
    }

    /// Copies into `dir`; `rename_after` starts renaming the copy right away (⌘D).
    fn copy_entry(
        &mut self,
        path: PathBuf,
        dir: PathBuf,
        rename_after: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = dir.clone();
        self.run(
            move || copy_into(&path, &dir),
            window,
            cx,
            move |this, result, window, cx| match result {
                Ok(copy) => {
                    this.reread([target], cx);
                    this.select_when_shown(copy.clone());
                    this.changed(cx);
                    if rename_after {
                        this.rename_when_shown(copy, window, cx);
                    }
                }
                Err(err) => cx.emit(FileTreeEvent::Error {
                    title: tr("Couldn't copy").into(),
                    body: err.to_string().into(),
                }),
            },
        );
    }

    /// Renaming the copy: its row will appear after the directory is re-read.
    fn rename_when_shown(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.row_index(&path).is_some() {
            return self.start_rename(path, window, cx);
        }
        cx.spawn_in(window, async move |this, cx| {
            // Re-reading takes a fraction of a millisecond; we wait a few frames at most.
            for _ in 0..30 {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let shown = this
                    .update_in(cx, |this, window, cx| {
                        let shown = this.row_index(&path).is_some();
                        if shown && this.edit.is_none() {
                            this.start_rename(path.clone(), window, cx);
                        }
                        shown
                    })
                    .unwrap_or(true);
                if shown {
                    break;
                }
            }
        })
        .detach();
    }

    fn duplicate(&mut self, _: &Duplicate, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        let dir = self.tree.target_dir(path.parent());
        self.copy_entry(path, dir, true, window, cx);
    }

    /// ⌥⌘C and ⌥⇧⌘C: the path of the selected item (of the root, if nothing is selected) to the
    /// clipboard.
    fn copy_path(&mut self, relative: bool, cx: &mut Context<Self>) {
        let path = self.selected.clone().unwrap_or_else(|| self.root.clone());
        let text = if relative {
            relative_path(&self.root, &path)
        } else {
            path.display().to_string()
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    fn reveal_in_finder(&mut self, _: &RevealInFinder, _: &mut Window, cx: &mut Context<Self>) {
        let path = self.selected.clone().unwrap_or_else(|| self.root.clone());
        cx.reveal_path(&path);
    }

    // --- Mouse ---

    /// Clicking a row works like in VS Code: the file opens, but focus stays in the tree (so you
    /// can keep browsing); double-clicking a file moves focus to the editor. A directory expands or
    /// collapses on the first click; the second click of a double-click leaves it alone.
    fn click_row(
        &mut self,
        path: PathBuf,
        click_count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.selected = Some(path.clone());
        self.reveal_target = None;
        if !self.tree.is_dir(&path) {
            cx.emit(FileTreeEvent::Open {
                path,
                focus: click_count >= 2,
            });
        } else if click_count == 1 {
            self.activate(path, false, cx);
        }
        cx.notify();
    }

    /// Right-click: selects the row (`None` means empty space, i.e. the root) and opens the menu at
    /// the cursor.
    fn secondary_click(
        &mut self,
        path: Option<PathBuf>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.selected = path.clone();
        self.reveal_target = None;
        let can_paste = self.can_paste(cx);
        // The plugins' items: for the row, or for the root on empty space (part 8.2).
        let plugins = self.plugins.clone();
        let target = crate::plugins::menus::MenuTarget {
            location: flux_plugin::manifest::MenuLocation::Tree,
            selection: false,
            paths: vec![path.clone().unwrap_or_else(|| self.root.clone())],
        };
        // Git: the history of a file or a directory of a repository (not of an untracked one).
        let history = path.clone().filter(|path| {
            self.git.as_ref().is_some_and(|git| {
                let git = git.read(cx);
                git.repo_index(path).is_some()
                    && git.status_of(path) != Some(flux_git::FileStatus::Untracked)
            })
        });
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx)
                .entry(tr("New File"), NewFile)
                .entry(tr("New Folder"), NewFolder)
                .separator();
            let menu = match path {
                Some(_) => menu
                    .entry(tr("Rename"), Rename)
                    .entry(tr("Duplicate"), Duplicate)
                    .entry(tr("Move to Trash"), MoveToTrash)
                    .separator()
                    .entry(tr("Cut"), Cut)
                    .entry(tr("Copy"), Copy)
                    .entry_if(can_paste, tr("Paste"), Paste)
                    .separator()
                    .entry(tr("Copy Path"), CopyPath)
                    .entry(tr("Copy Relative Path"), CopyRelativePath),
                None => menu
                    .entry_if(can_paste, tr("Paste"), Paste)
                    .entry(tr("Collapse All"), CollapseAll)
                    .separator()
                    .entry(tr("Copy Path"), CopyPath),
            };
            let menu = match history {
                Some(path) => menu
                    .separator()
                    .entry(
                        tr("Show History"),
                        crate::git::ShowHistory { path, lines: None },
                    )
                    .separator(),
                None => menu,
            };
            let menu = menu.entry(tr("Reveal in Finder"), RevealInFinder);
            // Agent: the file or the folder as a mention in the current chat's message.
            let menu = match path {
                Some(path) => {
                    let ui = Theme::ui(cx);
                    match crate::base::agent_registry::default_enabled_factory(cx) {
                        Some(factory) => {
                            let desc = factory.descriptor();
                            menu.separator().entry_with_icon(
                                crate::agents::actions::send_to_default_label(cx),
                                crate::base::icons::agent_icon_name(&desc.icon),
                                crate::base::icons::agent_brand_color(desc, ui),
                                crate::agents::actions::SendPathsToClaude(vec![path]),
                            )
                        }
                        None => menu.separator().entry_with_icon(
                            tr("Connect an agent…"),
                            IconName::Agents,
                            ui.text_muted,
                            crate::agents::OpenSettings,
                        ),
                    }
                }
                None => menu,
            };
            match &plugins {
                Some(plugins) => crate::plugins::menus::append(menu, plugins, &target, cx),
                None => menu,
            }
        });
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(Menu {
            menu,
            position,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    /// Closes the menu (if it is still the same one); Esc in the menu returns focus to the tree.
    fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.menu = None;
        if had_focus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }

    /// Focus is in the tree when it is on the tree itself, on the name edit field or on its menu.
    /// The field and the menu are checked directly: in the first frame after creation they are not
    /// in the focus tree yet.
    fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
            || self
                .edit
                .as_ref()
                .is_some_and(|edit| edit.input.focus_handle(cx).is_focused(window))
            || self
                .menu
                .as_ref()
                .is_some_and(|menu| menu.menu.focus_handle(cx).is_focused(window))
    }

    /// ⇧F10: the menu for the selected row (for the root, if nothing is selected), opened below it,
    /// as after a click.
    fn show_context_menu(
        &mut self,
        _: &ShowContextMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (bounds, offset) = {
            let state = self.scroll.0.borrow();
            (state.base_handle.bounds(), state.base_handle.offset())
        };
        let row = self
            .selected_index()
            .map(|index| (self.list_index(index), &self.rows[index]));
        let (top, depth) = match row {
            Some((index, row)) => (index as f32 + 1., row.depth),
            None => (0., 0),
        };
        let position = gpui::point(
            bounds.left() + px(name_offset(depth)),
            bounds.top() + offset.y + px(top * ROW_HEIGHT),
        );
        self.secondary_click(self.selected.clone(), position, window, cx);
    }

    pub(in crate::project::ui::file_tree) fn set_drop_target(
        &mut self,
        target: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if self.drop_target != target {
            let before = std::mem::replace(&mut self.drop_target, target);
            self.drop_fade = motion::enabled().then(|| (before, Instant::now()));
            cx.notify();
        }
    }

    /// How strongly the drop highlight shows on what `inside` says yes to (a target directory),
    /// 0 → 1: it crossfades ([`motion::FADE`]) from the previous target to the new one.
    fn drop_strength(&self, inside: impl Fn(&Path) -> bool, window: &Window) -> f32 {
        let now = self.drop_target.as_deref().is_some_and(&inside);
        let Some((before, since)) = &self.drop_fade else {
            return if now { 1. } else { 0. };
        };
        let was = before.as_deref().is_some_and(&inside);
        if now == was {
            return if now { 1. } else { 0. };
        }
        let progress = motion::animate(*since, motion::FADE, window);
        if now { progress } else { 1. - progress }
    }

    /// The list row under a window point, based on the previous frame's layout.
    fn list_index_at(&self, position: Point<Pixels>) -> Option<usize> {
        let state = self.scroll.0.borrow();
        let bounds = state.base_handle.bounds();
        if !bounds.contains(&position) {
            return None;
        }
        let y = f32::from(position.y - bounds.top() - state.base_handle.offset().y);
        let index = (y / ROW_HEIGHT).floor();
        (index >= 0.).then_some(index as usize)
    }

    /// Dragging over the panel: the target is the directory of the row under the cursor (for a
    /// file, its directory); below the rows and over the title bar, the root; outside the panel,
    /// nowhere.
    fn drag_over(&mut self, event: &DragMoveEvent<DraggedEntry>, cx: &mut Context<Self>) {
        let dragged = event.drag(cx).path.clone();
        let position = event.event.position;
        let target = event.bounds.contains(&position).then(|| {
            let over = self
                .list_index_at(position)
                .and_then(|index| self.list_row(index))
                .map(|row| row.path.clone());
            drop_dir(&self.tree, &dragged, over.as_deref())
        });
        self.set_drop_target(target.flatten(), cx);
    }

    fn drop_entry(&mut self, entry: &DraggedEntry, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = self.drop_target.take() else {
            return;
        };
        cx.notify();
        self.move_entry(entry.path.clone(), dir, window, cx);
    }

    /// Files dragged from Finder or Explorer over the panel: the target is found as for a row
    /// ([`FileTreePanel::drag_over`]), for the files that can go there ([`files_drop_dir`]).
    fn drag_files_over(&mut self, event: &DragMoveEvent<ExternalPaths>, cx: &mut Context<Self>) {
        let position = event.event.position;
        let target = event.bounds.contains(&position).then(|| {
            let over = self
                .list_index_at(position)
                .and_then(|index| self.list_row(index))
                .map(|row| row.path.clone());
            files_drop_dir(&self.tree, event.drag(cx).paths(), over.as_deref())
        });
        self.set_drop_target(target.flatten(), cx);
    }

    /// Files dropped from Finder or Explorer are copied into the target, as ⌘V copies them; the
    /// ones already in it stay as they are.
    fn drop_files(&mut self, files: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = self.drop_target.take() else {
            return;
        };
        cx.notify();
        let paths = files
            .paths()
            .iter()
            .filter(|path| can_drop_into(path, &dir))
            .cloned()
            .collect();
        self.paste_paths(paths, dir, false, None, window, cx);
    }

    /// The tree row at a list index; for the new-file field row, `None`.
    fn list_row(&self, index: usize) -> Option<&Row> {
        match self.new_entry_slot() {
            Some((at, ..)) if index == at => None,
            Some((at, ..)) if index > at => self.rows.get(index - 1),
            _ => self.rows.get(index),
        }
    }

    // --- Rendering ---

    /// Title bar: the "new file", "new folder" and "collapse all" buttons on the right (the project's
    /// name is in the window's title bar, not repeated here). A drop on it moves into the root, a
    /// right click opens the root's menu.
    fn render_header(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let dropping_root = self.drop_strength(|target| target == self.root, window);
        div()
            .id("file-tree-header")
            .relative()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .pl(px(ROW_INSET + ROW_PADDING + 2.))
            .pr(px(ROW_INSET))
            .flex()
            .items_center()
            .gap_0p5()
            .when(dropping_root > 0., |header| {
                header.child(
                    drop_overlay(ui)
                        .top(px(ROW_INSET))
                        .bottom(px(2.))
                        .opacity(dropping_root),
                )
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.secondary_click(None, event.position, window, cx)
                }),
            )
            .child(div().flex_1())
            .child(self.header_button(
                ("new-file", IconName::FilePlus, tr("New File")),
                &NewFile,
                window,
                cx,
                |this, window, cx| this.new_entry(EntryKind::File, window, cx),
            ))
            .child(self.header_button(
                ("new-folder", IconName::FolderPlus, tr("New Folder")),
                &NewFolder,
                window,
                cx,
                |this, window, cx| this.new_entry(EntryKind::Dir, window, cx),
            ))
            .child(self.header_button(
                ("collapse-all", IconName::CollapseAll, tr("Collapse All")),
                &CollapseAll,
                window,
                cx,
                |this, window, cx| this.collapse_all(&CollapseAll, window, cx),
            ))
    }

    /// Title bar button: the tooltip shows the key binding from the tree's keymap; a click moves
    /// focus to the tree and runs the action.
    fn header_button(
        &self,
        (id, name, label): (&'static str, IconName, &'static str),
        action: &dyn Action,
        window: &Window,
        cx: &mut Context<Self>,
        run: fn(&mut Self, &mut Window, &mut Context<Self>),
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let keys = ui::shortcut_in(action, &self.focus_handle, window, cx);
        ui::icon_button(id, name, ui)
            .tooltip(ui::tooltip(label, keys))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                window.focus(&this.focus_handle);
                run(this, window, cx)
            }))
    }

    fn render_item(
        &mut self,
        index: usize,
        slot: Option<(usize, usize, EntryKind)>,
        focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match slot {
            Some((at, depth, kind)) if index == at => self.render_new_entry(index, depth, kind, cx),
            Some((at, ..)) if index > at => self.render_row(index - 1, index, focused, window, cx),
            _ => self.render_row(index, index, focused, window, cx),
        }
    }

    fn render_row(
        &mut self,
        row_index: usize,
        list_index: usize,
        focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(row) = self.rows.get(row_index) else {
            return div().into_any_element();
        };
        let selected = self.selected.as_ref() == Some(&row.path);
        // The drop band of the target, crossfading from the previous target's.
        let band_of = |target: Option<&Path>| {
            target
                .filter(|target| *target != self.root)
                .and_then(|target| drop_band(&self.rows, target, row_index))
        };
        let band = band_of(self.drop_target.as_deref());
        let band_before = self
            .drop_fade
            .as_ref()
            .and_then(|(before, _)| band_of(before.as_deref()));
        let band_strength = self.drop_strength(
            |target| target != self.root && band_of(Some(target)).is_some(),
            window,
        );
        let band = band.or(band_before).filter(|_| band_strength > 0.);
        let unfold = self
            .disclosure
            .unfold(row_index, window)
            .min(self.reflow.unfold(&row.path, window));
        let shift = self.reflow.glide(&row.path, window);
        let cover = if unfold < 1. {
            self.cover(row_index)
        } else {
            0.
        };
        // On the 30 fps grid ([`FileTreePanel::glow_on_tick`]), not every frame.
        let glow = self
            .glow
            .as_ref()
            .filter(|glow| glow.path == row.path)
            .and_then(|glow| glow.since)
            .map(|since| motion::progress(since, GLOW))
            .filter(|progress| *progress < 1.);
        let cut = self
            .clipboard
            .as_ref()
            .is_some_and(|clipboard| clipboard.cut && row.path.starts_with(&clipboard.path));
        let renaming = matches!(
            &self.edit,
            Some(Edit { target: EditTarget::Rename { path }, .. }) if *path == row.path
        );
        let muted = row.ignored || cut;
        // While the name is being edited, the icon follows what has been typed: `.rs` → the Rust
        // icon.
        let typed = self
            .edit
            .as_ref()
            .filter(|_| renaming)
            .map(|edit| edit.input.read(cx).text());
        let chevron = (row.kind == EntryKind::Dir)
            .then(|| self.disclosure.chevron(&row.path, row.expanded, window));
        let icon = match chevron {
            // The folder crossfades from closed to open as its chevron turns.
            Some(openness) if openness > 0. && openness < 1. => {
                folder_icon_turning(openness, muted, &ui)
            }
            _ => {
                let mut file = match row.kind {
                    EntryKind::Dir => folder_icon(row.expanded, &ui),
                    EntryKind::File => file_icon(typed.as_deref().unwrap_or(&row.name), &ui),
                };
                if muted {
                    file.color = UiColors::tint(file.color, MUTED_ICON_ALPHA);
                }
                file.render()
            }
        };
        // An id: the hover backdrop fades in and out.
        let body = row_body(row.depth, chevron, icon, ui).id("body");
        let body = if renaming {
            body.child(self.render_edit_field(ui))
        } else {
            body.child(self.row_name(row, muted, cx))
        };
        let selection = if !selected {
            gpui::transparent_black()
        } else if focused {
            ui.list_selected
        } else {
            ui.list_selected_inactive
        };
        let body = match (band, glow) {
            (Some((top, bottom)), _) => body
                .bg(motion::mix(selection, ui.drop_target, band_strength))
                .rounded(px(0.))
                .when(top, |body| body.rounded_t(px(RADIUS_SM)))
                .when(bottom, |body| body.rounded_b(px(RADIUS_SM)))
                .into_any_element(),
            (None, Some(progress)) => body
                .bg(motion::mix(
                    UiColors::tint(ui.accent, GLOW_ALPHA),
                    selection,
                    progress,
                ))
                .into_any_element(),
            // The tree's focus coming or going fades the selection between its colors; keyed by
            // the row, so a selection moved with the keys is simply there.
            (None, None) if selected => body
                .with_transition(
                    gpui::ElementId::Path(row.path.as_path().into()),
                    selection,
                    motion::FADE,
                    |body, color| body.bg(color),
                )
                .into_any_element(),
            (None, None) => body
                .group_hover(ROW_GROUP, move |style| style.bg(ui.hover))
                .into_any_element(),
        };
        if renaming {
            let shell = row_shell(list_index).child(body);
            return reflow_style(shell, unfold, shift, cover).into_any_element();
        }
        let (click, secondary) = (row.path.clone(), row.path.clone());
        let dragged = DraggedEntry {
            path: row.path.clone(),
            name: row.name.clone().into(),
            is_dir: row.kind == EntryKind::Dir,
        };
        let shell = row_shell(list_index)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(click.clone(), event.click_count(), window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.secondary_click(Some(secondary.clone()), event.position, window, cx)
                }),
            )
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .child(body);
        reflow_style(shell, unfold, shift, cover).into_any_element()
    }

    /// A row's name: a changed file in its Git status color, a directory with changes inside in the
    /// modified one, a wholly untracked directory in the untracked one (as the Project view of
    /// JetBrains IDEs colors them). A new color fades in ([`motion::FADE`]), keyed by the path.
    fn row_name(&self, row: &Row, muted: bool, cx: &App) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let status = self.git.as_ref().and_then(|git| {
            let git = git.read(cx);
            match row.kind {
                EntryKind::File => git.status_of(&row.path),
                EntryKind::Dir => git.dir_status(&row.path),
            }
        });
        let color = match status {
            _ if muted => ui.dim,
            Some(status) => crate::git::status_color(status, &ui),
            None => ui.foreground,
        };
        div()
            .ml(px(NAME_GAP))
            .min_w_0()
            .truncate()
            .child(row.name.clone())
            .with_transition(
                gpui::ElementId::Path(row.path.as_path().into()),
                color,
                motion::FADE,
                |name, color| name.text_color(color),
            )
    }

    /// How much of the coming row at `index` the rows below still cover as they slide away to make
    /// room for it, 0 → 1: a coming row shows only where they have left.
    fn cover(&self, index: usize) -> f32 {
        self.rows
            .iter()
            .enumerate()
            .skip(index + 1)
            .take(COVER_SCAN)
            .find(|(_, row)| !self.reflow.unfolding(&row.path))
            .map_or(0., |(next, row)| {
                let top = next as f32 + self.reflow.offset(&row.path);
                ((index + 1) as f32 - top).clamp(0., 1.)
            })
    }

    /// While a row glows, the tree is drawn again on the 30 fps grid of the pulses
    /// (`gpui::until_next_animation_tick`): a slow fade needs no 120 frames a second.
    fn glow_on_tick(&mut self, cx: &mut Context<Self>) {
        let glowing = self
            .glow
            .as_ref()
            .and_then(|glow| glow.since)
            .is_some_and(|since| motion::running(since, GLOW));
        if !glowing || self.glow_tick {
            return;
        }
        self.glow_tick = true;
        let wait = gpui::until_next_animation_tick();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |this, cx| {
                this.glow_tick = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The row of the new file or directory field: the file icon follows the name being typed.
    fn render_new_entry(
        &self,
        list_index: usize,
        depth: usize,
        kind: EntryKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let typed = self
            .edit
            .as_ref()
            .map(|edit| edit.input.read(cx).text())
            .unwrap_or_default();
        let file = match kind {
            EntryKind::Dir => folder_icon(false, &ui),
            EntryKind::File => file_icon(&typed, &ui),
        };
        row_shell(list_index)
            .child(
                row_body(
                    depth,
                    (kind == EntryKind::Dir).then_some(0.),
                    file.render(),
                    ui,
                )
                .bg(ui.list_selected_inactive)
                .child(self.render_edit_field(ui)),
            )
            .into_any_element()
    }

    /// Name edit field; an error is shown as a box under the field, on top of the neighboring rows.
    /// The box fades in ([`motion::Appear::fade`]); while it stays, another message fades in as the
    /// box grows or shrinks to it ([`motion::glide_height`]).
    fn render_edit_field(&self, ui: UiColors) -> AnyElement {
        let Some(edit) = &self.edit else {
            return div().into_any_element();
        };
        div()
            .key_context("FileTreeEdit")
            .relative()
            .flex_1()
            .min_w_0()
            .ml(px(NAME_GAP - 2.))
            .child(edit.input.clone())
            .children(edit.error.clone().map(|error| {
                let message = motion::Appear::fade().apply(
                    error.clone(),
                    div()
                        .flex()
                        .items_start()
                        .gap_1p5()
                        .child(icon(IconName::Error, ui.error).size(px(13.)).mt(px(1.)))
                        .child(div().min_w_0().child(error)),
                );
                let error_box = div()
                    .absolute()
                    .top(relative(1.))
                    .mt_1()
                    .left_0()
                    .min_w(px(180.))
                    .max_w(px(320.))
                    .px_2()
                    .py_1p5()
                    .rounded(px(RADIUS_MD))
                    // Opaque: the text of the neighboring rows lies under the box.
                    .bg(UiColors::tint(ui.elevated, 1.))
                    .border_1()
                    .border_color(UiColors::tint(ui.error, 0.6))
                    .shadow(ui::popover_shadow(ui))
                    .whitespace_normal()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.foreground)
                    .child(motion::glide_height("file-tree-edit-error-height", message));
                deferred(motion::Appear::fade().apply("file-tree-edit-error", error_box))
                    .with_priority(1)
            }))
            .into_any_element()
    }
}

/// While the rows reflow, the rows the list doesn't draw: the ones that went, fading where they
/// were as the rows below close over them, and the ones gliding into sight from past the rows the
/// list draws. Over the list, without the mouse.
impl gpui::UniformListDecoration for FileTreePanel {
    fn compute(
        &self,
        visible: Range<usize>,
        _: gpui::Bounds<Pixels>,
        _: Point<Pixels>,
        _: Pixels,
        _: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        // Tree rows → list rows: the new-file field takes a row.
        let slot = self.new_entry_slot().map(|(at, ..)| at);
        let list_top = |index: usize, top: f32| match slot {
            Some(at) if index >= at => top + 1.,
            _ => top,
        };
        let mut rows = Vec::new();
        for gone in &self.reflow.went {
            let progress = motion::animate(gone.since, motion::SMOOTH, window);
            let anchor = gone.anchor.map_or((0, -1.), |anchor| {
                let top = anchor as f32 + self.reflow.offset(&self.rows[anchor].path);
                (anchor, list_top(anchor, top))
            });
            let top = anchor.1 + gone.below;
            let cover = gone.next.map_or(0., |next| {
                let next_top = next as f32 + self.reflow.offset(&self.rows[next].path);
                (top + 1. - list_top(next, next_top)).clamp(0., 1.)
            });
            let opacity = (1. - cover).min(1. - progress);
            if opacity > 0. {
                rows.push(self.still_row(&gone.row, top, opacity, cx));
            }
        }
        let (start, end) = (visible.start as f32, visible.end as f32);
        let page = visible.len();
        let past = (visible.end.min(self.rows.len())..(visible.end + page).min(self.rows.len()))
            .chain(visible.start.saturating_sub(page)..visible.start.min(self.rows.len()));
        for index in past {
            let row = &self.rows[index];
            let offset = self.reflow.glide(&row.path, window);
            let top = list_top(index, index as f32 + offset);
            if offset != 0. && top < end && top + 1. > start {
                rows.push(self.still_row(row, top, 1., cx));
            }
        }
        motion::inert(div().size_full().children(rows)).into_any_element()
    }
}

impl FileTreePanel {
    /// A row drawn by itself `top` rows down the list, as it looks at rest: one that went, or one
    /// gliding into sight ([`gpui::UniformListDecoration`]).
    fn still_row(&self, row: &Row, top: f32, opacity: f32, cx: &App) -> AnyElement {
        let ui = Theme::ui(cx);
        let mut file = match row.kind {
            EntryKind::Dir => folder_icon(row.expanded, &ui),
            EntryKind::File => file_icon(&row.name, &ui),
        };
        if row.ignored {
            file.color = UiColors::tint(file.color, MUTED_ICON_ALPHA);
        }
        let chevron = (row.kind == EntryKind::Dir).then_some(if row.expanded { 1. } else { 0. });
        div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(top * ROW_HEIGHT))
            .h(px(ROW_HEIGHT))
            .px(px(ROW_INSET))
            .whitespace_nowrap()
            .opacity(opacity)
            .child(
                row_body(row.depth, chevron, file.render(), ui).child(self.row_name(
                    row,
                    row.ignored,
                    cx,
                )),
            )
            .into_any_element()
    }
}

impl Focusable for FileTreePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for FileTreePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        self.glow_on_tick(cx);
        self.reflow.settle();
        let slot = self.new_entry_slot();
        let count = self.rows.len() + usize::from(slot.is_some());
        let list = uniform_list(
            "file-tree-rows",
            count,
            cx.processor(move |this, range: Range<usize>, window, cx| {
                let focused = this.is_focused(window, cx);
                range
                    .map(|index| this.render_item(index, slot, focused, window, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.scroll.clone())
        .when(self.reflow.drawing(), |list| {
            list.with_decoration(cx.entity())
        })
        .size_full();
        let dropping_root = self.drop_strength(|target| target == self.root, window);
        // The handle was released anywhere: the drag is over and the highlight goes away.
        self.resizing &= cx.has_active_drag();
        // A separate context applies while a name is being edited: the tree's keys (arrow keys, ⌫,
        // Space) are inactive.
        let context = if self.edit.is_some() {
            "FileTree editing"
        } else {
            "FileTree"
        };
        div()
            .key_context(context)
            .track_focus(&self.focus_handle)
            .relative()
            .flex_none()
            .w(px(self.width.get()))
            .h_full()
            .flex()
            .flex_col()
            .font_family(theme::UI_FONT)
            .text_size(px(TEXT_SIZE))
            .text_color(ui.foreground)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                this.move_selection(|current, _| current.map_or(0, |i| i + 1), cx)
            }))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                this.move_selection(|current, _| current.map_or(0, |i| i.saturating_sub(1)), cx)
            }))
            .on_action(
                cx.listener(|this, _: &SelectFirst, _, cx| this.move_selection(|_, _| 0, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectLast, _, cx| {
                    this.move_selection(|_, len| len - 1, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &SelectNextPage, _, cx| {
                let page = this.page_rows();
                this.move_selection(|current, _| current.map_or(0, |i| i + page), cx)
            }))
            .on_action(cx.listener(|this, _: &SelectPreviousPage, _, cx| {
                let page = this.page_rows();
                this.move_selection(
                    |current, _| current.map_or(0, |i| i.saturating_sub(page)),
                    cx,
                )
            }))
            .on_action(cx.listener(Self::expand))
            .on_action(cx.listener(Self::collapse))
            .on_action(cx.listener(|this, _: &Open, _, cx| {
                if let Some(path) = this.selected.clone() {
                    this.activate(path, true, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &OpenKeepFocus, _, cx| {
                if let Some(path) = this.selected.clone() {
                    this.activate(path, false, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &NewFile, window, cx| {
                this.new_entry(EntryKind::File, window, cx)
            }))
            .on_action(cx.listener(|this, _: &NewFolder, window, cx| {
                this.new_entry(EntryKind::Dir, window, cx)
            }))
            .on_action(cx.listener(|this, _: &Rename, window, cx| {
                if let Some(path) = this.selected.clone() {
                    this.start_rename(path, window, cx)
                }
            }))
            .on_action(cx.listener(Self::duplicate))
            .on_action(cx.listener(Self::move_to_trash))
            .on_action(cx.listener(|this, _: &Cut, _, cx| this.set_clipboard(true, cx)))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.set_clipboard(false, cx)))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(|this, _: &CopyPath, _, cx| this.copy_path(false, cx)))
            .on_action(cx.listener(|this, _: &CopyRelativePath, _, cx| this.copy_path(true, cx)))
            .on_action(cx.listener(Self::reveal_in_finder))
            .on_action(cx.listener(Self::collapse_all))
            .on_action(cx.listener(Self::show_context_menu))
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(Self::confirm_edit))
            .on_action(
                cx.listener(|this, _: &CancelEdit, window, cx| this.cancel_edit(true, window, cx)),
            )
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedEntry>, _, cx| {
                    this.drag_over(event, cx)
                }),
            )
            .on_drop(cx.listener(|this, entry: &DraggedEntry, window, cx| {
                this.drop_entry(entry, window, cx)
            }))
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<ExternalPaths>, _, cx| {
                    this.drag_files_over(event, cx)
                }),
            )
            .on_drop(cx.listener(|this, files: &ExternalPaths, window, cx| {
                this.drop_files(files, window, cx)
            }))
            .on_drag_move(cx.listener(
                |this, event: &DragMoveEvent<ui::DraggedLeftIslandEdge>, _, cx| {
                    // The handle sits in the gap to the right of the edge: the panel edge follows
                    // the mouse without jumping.
                    let width = f32::from(event.event.position.x - event.bounds.left())
                        - ui::resize_handle_center(ui::style(cx));
                    this.width.set(width);
                    this.resizing = true;
                    cx.notify();
                },
            ))
            .child(self.render_header(window, cx))
            .child(
                div()
                    .id("file-tree-list")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    // The insets are on the wrapper: row geometry (`list_index_at`) is computed
                    // from the bounds of the list itself.
                    .pt_0p5()
                    .pb_2()
                    .when(dropping_root > 0., |list| {
                        list.child(
                            drop_overlay(ui)
                                .top_0()
                                .bottom(px(ROW_INSET))
                                .opacity(dropping_root),
                        )
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, _| window.focus(&this.focus_handle)),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            this.secondary_click(None, event.position, window, cx)
                        }),
                    )
                    .child(list),
            )
            .child(ui::left_island_resize_handle(
                "file-tree-resize",
                self.resizing,
                ui::resize_handle_center(ui::style(cx)),
                ui,
            ))
            .child(ContextMenu::slot(
                "tree-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
            .child(files_drag_exit(cx))
    }
}
