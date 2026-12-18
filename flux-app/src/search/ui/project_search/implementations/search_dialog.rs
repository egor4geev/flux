use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use flux_core::Document;
use flux_search::{
    FileMatches, GrepOptions, GrepSummary, QueryError, SearchQuery, is_name_query,
    match_file_names, search_project, walk_files,
};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, EventEmitter, FocusHandle,
    Focusable, FontWeight, HighlightStyle, Render, ScrollStrategy, SharedString, StyledText,
    UniformListScrollHandle, Window, div, px, relative, uniform_list,
};

use crate::base::icons::{IconName, file_icon, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::picker::highlighted_text;
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, keymap, motion};
use crate::editor::Editor;
use crate::i18n::{tr, trf, trn};
use crate::search::api::ProjectSearchEvent;
use crate::search::ui::project_search::{
    Close, FileHit, FocusEditor, Heading, NamedFiles, OpenMatch, Pick, Preview, ProjectSearch, Row,
    SelectNextMatch, SelectNextPage, SelectPreviousMatch, SelectPreviousPage, Status,
    ToggleCaseSensitive, ToggleRegex, ToggleWholeWord, display_text, fallback_row, insert_sorted,
    layout, location_for, match_count, match_ordinal, next_selectable_row, preview_matches, pulse,
    read_preview, row_of_named, rows_of_file, single_line_label, split_named, split_path,
    status_text, step_rows,
};

/// Pause after the query changes: a word typed in one go triggers a single search.
const SEARCH_DELAY: Duration = Duration::from_millis(150);

/// A list row: the file header and a line with matches have the same height (`uniform_list`).
const ROW_HEIGHT: f32 = 26.;

/// The line-number column (the number is right-aligned) and the indent before it: the number sits
/// under the file icon.
const LINE_NUMBER_WIDTH: f32 = 40.;

const LINE_INDENT: f32 = 10.;

/// The share of the window height given to the preview.
const PREVIEW_HEIGHT: f32 = 0.46;

const PREVIEW_HEADER_HEIGHT: f32 = 34.;

/// PageUp/PageDown step: this many matches.
const PAGE_MATCHES: usize = 10;

/// The status does not stretch any wider: long text is only partly visible.
const STATUS_MAX_WIDTH: f32 = 420.;

pub(in crate::search::ui::project_search) const NAMED_FILES_EXPANDED: usize = 100;

/// The width of a file header's chevron: a file found by name keeps its icon in the same column.
const CHEVRON_WIDTH: f32 = 12.;

impl EventEmitter<ProjectSearchEvent> for ProjectSearch {}

impl ProjectSearch {
    pub fn new(root: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| {
            TextInput::new(tr("Search in project"), cx)
                .code()
                .icon(IconName::Search)
        });
        let subscription = cx.subscribe_in(&query, window, |this, _, event, _, cx| match event {
            InputEvent::Changed => this.schedule_search(cx),
        });
        let status = if root.is_some() {
            Status::Idle
        } else {
            Status::NoRoot
        };
        Self {
            root,
            open: false,
            query,
            case_sensitive: false,
            whole_word: false,
            regex: false,
            results: Vec::new(),
            collapsed: HashSet::new(),
            disclosure: motion::Disclosure::default(),
            closed: None,
            rows: Vec::new(),
            found: (0, 0),
            selected: None,
            selection_pinned: false,
            status,
            cancel: Arc::new(AtomicBool::new(false)),
            search: None,
            scroll: UniformListScrollHandle::new(),
            preview: Preview::default(),
            last_query: String::new(),
            named: NamedFiles::default(),
            _subscription: subscription,
        }
    }

    /// New project root: the results are cleared; an open window with a query searches again.
    pub fn set_root(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        self.root = root;
        self.cancel_search();
        // The files by name go first: the rows are rebuilt without them.
        self.named.clear();
        self.named.paths = None;
        self.clear_results();
        self.preview = Preview::default();
        self.status = if self.root.is_some() {
            Status::Idle
        } else {
            Status::NoRoot
        };
        if self.open {
            self.walk_files(cx);
            self.schedule_search(cx);
        }
        cx.notify();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The window as Workspace draws it over the islands (`window` — its frame): growing in as a
    /// dialog while open; once closed, fading out for [`motion::EXIT`], drawn but taking no input.
    /// `None` — not shown.
    pub(crate) fn present<E>(&self, window: E) -> Option<AnyElement>
    where
        E: Styled + IntoElement + 'static,
    {
        if self.open {
            return Some(motion::Appear::dialog().apply("project-search", window));
        }
        self.closed
            .filter(|since| motion::running(*since, motion::EXIT))?;
        let leaving = window.with_animation(
            "project-search-leaving",
            Animation::new(motion::EXIT.duration()),
            |window, t| motion::leaving_style(window, motion::EXIT.ease(t), (0.5, 0.)),
        );
        Some(motion::inert(leaving).into_any_element())
    }

    /// The window closed: it fades out.
    fn closing(&mut self) {
        if self.open {
            self.closed = motion::enabled().then(Instant::now);
        }
        self.open = false;
    }

    /// cmd-shift-f: opens a closed window and moves focus to the query field (`seed` is the text
    /// for it, e.g. the selection); focuses an open window that does not have focus; closes a
    /// focused one.
    pub fn toggle(&mut self, seed: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let input_focus = self.query.focus_handle(cx);
        if self.open && input_focus.is_focused(window) {
            return self.close(cx);
        }
        let reopened = !self.open;
        self.open = true;
        // Files may have been added, removed or renamed while the window was hidden.
        if reopened {
            self.walk_files(cx);
        }
        let current = self.query.read(cx).text();
        match seed {
            // The new text starts the search by itself (`InputEvent::Changed`).
            Some(seed) if seed != current => {
                self.query.update(cx, |query, cx| query.set_text(&seed, cx));
            }
            // Files may have changed while the window was hidden.
            _ if reopened && !current.is_empty() => self.schedule_search(cx),
            _ => {}
        }
        self.query.update(cx, |query, cx| query.select_all(cx));
        window.focus(&input_focus);
        cx.notify();
    }

    /// Esc (in the window, or in the editor when there is nothing to clear there), ×, cmd-shift-f
    /// from the field, opening a match: the window hides and focus goes to the editor.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.closing();
        cx.emit(ProjectSearchEvent::FocusEditor);
        cx.notify();
    }

    /// Hides the window without returning focus: a click outside the window, another window on top
    /// (the Workspace manages focus).
    pub fn hide(&mut self, cx: &mut Context<Self>) {
        self.closing();
        cx.notify();
    }

    // --- Search ---

    fn search_query(&self, cx: &App) -> SearchQuery {
        SearchQuery {
            text: self.query.read(cx).text(),
            case_sensitive: self.case_sensitive,
            whole_word: self.whole_word,
            regex: self.regex,
        }
    }

    /// The query or a toggle changed: the previous search is canceled immediately, and the new one
    /// starts after a pause.
    fn schedule_search(&mut self, cx: &mut Context<Self>) {
        self.cancel_search();
        let query = self.search_query(cx);
        self.named.expanded = false;
        let Some(root) = self.root.clone() else {
            self.named.clear();
            self.clear_results();
            self.preview = Preview::default();
            self.status = Status::NoRoot;
            return cx.notify();
        };
        if query.is_empty() {
            self.named.clear();
            self.clear_results();
            self.preview = Preview::default();
            self.status = Status::Idle;
            return cx.notify();
        }
        let cancel = self.cancel.clone();
        self.search = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            let started = this.update(cx, |this, cx| {
                this.clear_results();
                this.status = Status::Searching;
                // The files by name are matched alongside; until they come, those of the
                // previous query stay (no flicker while typing).
                this.match_names(cx);
                cx.notify();
            });
            if started.is_err() {
                return;
            }
            let (sender, mut receiver) = mpsc::unbounded();
            let search = cx.background_executor().spawn(async move {
                search_project(&root, &query, &GrepOptions::default(), &cancel, |file| {
                    sender.unbounded_send(file).ok();
                })
            });
            // The channel closes when the search finishes (the sender is dropped).
            while let Some(file) = receiver.next().await {
                let mut batch = vec![file];
                while let Ok(file) = receiver.try_recv() {
                    batch.push(file);
                }
                let added = this.update(cx, |this, cx| {
                    this.add_files(batch, cx);
                    cx.notify();
                });
                if added.is_err() {
                    return;
                }
            }
            let summary = search.await;
            this.update(cx, |this, cx| {
                this.finish(summary, cx);
                cx.notify();
            })
            .ok();
        }));
    }

    fn cancel_search(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::new(AtomicBool::new(false));
        self.search = None;
    }

    /// Clears the text results (the files by name are replaced when they are matched again). The
    /// preview stays until new results arrive, so it does not flicker while the search is running.
    fn clear_results(&mut self) {
        self.results.clear();
        self.collapsed.clear();
        self.found = (0, 0);
        self.rows = self.layout();
        self.selected = next_selectable_row(&self.rows, None, true);
        self.selection_pinned = false;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    /// A batch of files from the search: they are inserted in path order; the selection stays on
    /// the same row (if the user made it) or moves to the first one.
    fn add_files(&mut self, files: Vec<FileMatches>, cx: &mut Context<Self>) {
        let pinned = self.pinned();
        for file in files {
            self.found.0 += match_count(&file);
            self.found.1 += 1;
            insert_sorted(&mut self.results, file);
        }
        self.relayout(pinned, cx);
    }

    /// The rows for the current results and files by name.
    fn layout(&self) -> Vec<Row> {
        layout(
            self.named.shown(),
            self.named.more() > 0,
            &self.results,
            &self.collapsed,
        )
    }

    /// The rows laid out again; a file the user just expanded unfolds its rows.
    fn set_rows(&mut self) {
        self.rows = self.layout();
        let (rows, results) = (&self.rows, &self.results);
        self.disclosure
            .rows_changed(|path| rows_of_file(rows, results, path));
    }

    /// The row the user picked (arrows, click), to keep the selection on it when the rows change.
    fn pinned(&self) -> Option<Pick> {
        self.picked().filter(|_| self.selection_pinned)
    }

    fn picked(&self) -> Option<Pick> {
        match *self.rows.get(self.selected?)? {
            Row::Line { file, line } => Some(Pick::Line(self.results[file].path.clone(), line)),
            Row::NamedFile(hit) => Some(Pick::Named(self.named.hits[hit].path.clone())),
            Row::MoreFiles => Some(Pick::More),
            Row::Heading(_) | Row::TextNote | Row::File(_) => None,
        }
    }

    fn row_of_pick(&self, pick: &Pick) -> Option<usize> {
        self.rows.iter().position(|row| match (*row, pick) {
            (Row::Line { file, line }, Pick::Line(path, picked)) => {
                line == *picked && self.results[file].path == *path
            }
            (Row::NamedFile(hit), Pick::Named(path)) => self.named.hits[hit].path == *path,
            (Row::MoreFiles, Pick::More) => true,
            _ => false,
        })
    }

    /// The rows changed: the selection stays on the row the user picked, otherwise (or when it is
    /// gone) goes to the first row that can be picked — a file found by name, if there is one.
    fn relayout(&mut self, pinned: Option<Pick>, cx: &mut Context<Self>) {
        self.set_rows();
        self.selected = match pinned.and_then(|pick| self.row_of_pick(&pick)) {
            Some(row) => Some(row),
            None => {
                self.selection_pinned = false;
                next_selectable_row(&self.rows, None, true)
            }
        };
        self.sync_preview(cx);
    }

    // --- Files by name ---

    /// Walks the project's files in the background (the window opens, the root changes); when the
    /// walk ends, the query is matched against them again.
    fn walk_files(&mut self, cx: &mut Context<Self>) {
        self.named.cancel.store(true, Ordering::Relaxed);
        self.named.cancel = Arc::new(AtomicBool::new(false));
        let Some(root) = self.root.clone() else {
            self.named._walk = None;
            return;
        };
        let cancel = self.named.cancel.clone();
        let walk = cx.background_executor().spawn(async move {
            let paths = Mutex::new(Vec::new());
            walk_files(&root, &cancel, |path| {
                let path: Arc<str> = path.to_string_lossy().into();
                paths.lock().unwrap_or_else(|e| e.into_inner()).push(path);
            });
            paths.into_inner().unwrap_or_else(|e| e.into_inner())
        });
        self.named._walk = Some(cx.spawn(async move |this, cx| {
            let paths = walk.await;
            this.update(cx, |this, cx| {
                this.named.paths = Some(Arc::new(paths));
                this.match_names(cx);
            })
            .ok();
        }));
    }

    /// Matches the query against the files' names in the background; a query that can't be a name
    /// (spaces, the characters of code) and a regular expression find no files.
    fn match_names(&mut self, cx: &mut Context<Self>) {
        let query = self.query.read(cx).text();
        if self.regex || !is_name_query(&query) {
            if !self.named.hits.is_empty() {
                let pinned = self.pinned();
                self.named.clear();
                self.relayout(pinned, cx);
                cx.notify();
            }
            self.named._matching = None;
            return;
        }
        let Some(paths) = self.named.paths.clone() else {
            // The walk is running: it matches when it ends.
            return;
        };
        let matching = cx.background_executor().spawn(async move {
            let (found, total) = match_file_names(&query, &paths, NAMED_FILES_EXPANDED);
            let hits: Vec<FileHit> = found
                .into_iter()
                .map(|found| FileHit {
                    path: paths[found.index].clone(),
                    positions: found.positions,
                })
                .collect();
            (hits, total)
        });
        self.named._matching = Some(cx.spawn(async move |this, cx| {
            let (hits, total) = matching.await;
            this.update(cx, |this, cx| {
                let pinned = this.pinned();
                this.named.hits = hits;
                this.named.total = total;
                this.relayout(pinned, cx);
                cx.notify();
            })
            .ok();
        }));
    }

    /// «N more files»: all the files found by name; the selection goes to the first one that was
    /// hidden.
    fn expand_named(&mut self, cx: &mut Context<Self>) {
        let first_hidden = self.named.shown();
        self.named.expanded = true;
        self.set_rows();
        if let Some(row) = row_of_named(&self.rows, first_hidden) {
            self.selected = Some(row);
            self.selection_pinned = true;
        }
        self.sync_preview(cx);
        cx.notify();
    }

    fn finish(&mut self, summary: Result<GrepSummary, QueryError>, cx: &mut Context<Self>) {
        self.status = match summary {
            Ok(summary) => Status::Done(summary),
            Err(error) => Status::Error(error.message),
        };
        self.sync_preview(cx);
    }

    // --- Selection, collapsing and opening ---

    fn selected_match(&self) -> Option<(usize, usize)> {
        match self.rows.get(self.selected?)? {
            Row::Line { file, line } => Some((*file, *line)),
            _ => None,
        }
    }

    fn selected_row(&self) -> Option<Row> {
        self.rows.get(self.selected?).copied()
    }

    /// Selects the row `steps` steps forward or backward — a file found by name, «N more files» or
    /// a match (at the edge of the list, the outermost one).
    fn select_match(&mut self, forward: bool, steps: usize, cx: &mut Context<Self>) {
        let Some(row) = step_rows(&self.rows, self.selected, forward, steps) else {
            return;
        };
        self.select_row(row, cx);
        // Scrolls by the minimum amount: down, the row ends up at the bottom edge; up, at the top
        // edge, together with the file header or the heading if the row is the first under it.
        if forward {
            self.scroll.scroll_to_item(row, ScrollStrategy::Bottom);
        } else {
            let top = match row.checked_sub(1).map(|above| self.rows[above]) {
                Some(Row::File(_) | Row::Heading(_)) => row - 1,
                _ => row,
            };
            self.scroll.scroll_to_item(top, ScrollStrategy::Top);
        }
    }

    /// The user selected a row (arrows, click): the selection is pinned and the preview follows it.
    fn select_row(&mut self, row: usize, cx: &mut Context<Self>) {
        self.selected = Some(row);
        self.selection_pinned = true;
        self.show_preview(true, cx);
        cx.notify();
    }

    /// A click on a file header: collapses or expands its rows. A selection in a collapsed file
    /// moves to the nearest visible match.
    fn toggle_file(&mut self, file: usize, cx: &mut Context<Self>) {
        let picked = self.picked();
        let path = self.results[file].path.clone();
        let open = self.collapsed.remove(&path);
        if !open {
            self.collapsed.insert(path.clone());
        }
        self.disclosure.toggled(path, open);
        self.set_rows();
        self.selected = picked.and_then(|pick| {
            self.row_of_pick(&pick)
                .or_else(|| fallback_row(&self.rows, file))
        });
        self.sync_preview(cx);
        cx.notify();
    }

    /// Opens the selected match or file in the editor and closes the window; «N more files» shows
    /// the rest of the files.
    fn open_selected(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        match self.selected_row() {
            Some(Row::Line { file, line }) => {
                let location = location_for(&root, &self.results[file], line);
                cx.emit(ProjectSearchEvent::Open {
                    location,
                    focus: true,
                });
                self.close(cx);
            }
            Some(Row::NamedFile(hit)) => {
                let path = flux_platform::join_slashed(&root, &self.named.hits[hit].path);
                cx.emit(ProjectSearchEvent::OpenFile(path));
                self.close(cx);
            }
            Some(Row::MoreFiles) => self.expand_named(cx),
            _ => {}
        }
    }

    /// A click on a toggle or its shortcut: searches again and moves focus to the field.
    fn toggle_option(
        &mut self,
        option: fn(&mut Self) -> &mut bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = option(self);
        *value = !*value;
        self.schedule_search(cx);
        window.focus(&self.query.focus_handle(cx));
        cx.notify();
    }

    // --- Preview ---

    /// The preview follows the selection: for the same file, only the matches and the position are
    /// updated; for another file, it is read in the background (the previous one stays visible
    /// while it is being read). With no selection the preview is removed, except during a search in
    /// progress, when a selection is about to appear.
    fn sync_preview(&mut self, cx: &mut Context<Self>) {
        self.show_preview(false, cx);
    }

    /// [`ProjectSearch::sync_preview`]; `glide` — the user moved the selection: within the file
    /// shown the preview glides to the next result (a file shown anew is there at once, and so is
    /// what follows typing).
    fn show_preview(&mut self, glide: bool, cx: &mut Context<Self>) {
        let (path, selected) = match self.selected_row() {
            Some(Row::Line { file, line }) => (self.results[file].path.clone(), Some((file, line))),
            // A file found by name: its beginning.
            Some(Row::NamedFile(hit)) => (PathBuf::from(&*self.named.hits[hit].path), None),
            // «N more files»: the preview stays as it was.
            Some(Row::MoreFiles) => return,
            _ => {
                if self.status != Status::Searching {
                    self.preview = Preview::default();
                }
                return;
            }
        };
        if let Some((shown, editor)) = &self.preview.shown
            && *shown == path
        {
            self.preview.loading = None;
            self.preview.message = None;
            let show = move |editor: &mut Editor, position, cx: &mut Context<Editor>| {
                if glide {
                    editor.glide_to_position(position, cx);
                } else {
                    editor.show_position(position, cx);
                }
            };
            let Some((file, line)) = selected else {
                editor.update(cx, |editor, cx| {
                    editor.clear_search_highlights(cx);
                    show(editor, 0, cx);
                });
                return;
            };
            let (matches, active) = preview_matches(&self.results[file], line);
            let document_line = self.results[file].lines[line].line;
            editor.update(cx, |editor, cx| {
                let ranges: Vec<_> = matches
                    .iter()
                    .map(|(line, columns)| {
                        editor.position(*line, columns.start)..editor.position(*line, columns.end)
                    })
                    .collect();
                // A line may have no matches (the window of a long line cut them off).
                let position = active
                    .and_then(|active| ranges.get(active))
                    .map_or_else(|| editor.position(document_line, 0), |r| r.start);
                editor.set_search_highlights(ranges, active, cx);
                show(editor, position, cx);
            });
            return;
        }
        let already = self.preview.loading.as_ref() == Some(&path)
            || self
                .preview
                .message
                .as_ref()
                .is_some_and(|(failed, _)| *failed == path);
        let Some(root) = self.root.clone().filter(|_| !already) else {
            return;
        };
        self.preview.loading = Some(path.clone());
        let absolute = root.join(&path);
        let read = cx
            .background_executor()
            .spawn(async move { read_preview(&absolute) });
        self.preview._task = Some(cx.spawn(async move |this, cx| {
            let result = read.await;
            this.update(cx, |this, cx| this.preview_loaded(path, result, cx))
                .ok();
        }));
    }

    fn preview_loaded(
        &mut self,
        path: PathBuf,
        result: Result<Document, SharedString>,
        cx: &mut Context<Self>,
    ) {
        // The selection has already moved to another file, so this read is no longer needed.
        if self.preview.loading.as_ref() != Some(&path) {
            return;
        }
        self.preview.loading = None;
        match result {
            Ok(document) => {
                let editor = cx.new(|cx| Editor::preview(document, cx));
                self.preview.message = None;
                self.preview.shown = Some((path, editor));
                self.sync_preview(cx);
            }
            Err(message) => self.preview.message = Some((path, message)),
        }
        cx.notify();
    }

    // --- Rendering ---

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let toggle = |id: &'static str,
                      name: IconName,
                      on: bool,
                      label: &'static str,
                      action: &dyn gpui::Action,
                      option: fn(&mut ProjectSearch) -> &mut bool,
                      cx: &mut Context<Self>| {
            ui::toggle_button(id, name, on, ui)
                .tooltip(ui::tooltip(label, ui::shortcut_for(action, cx)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.toggle_option(option, window, cx)
                }))
        };
        let title = div()
            .flex()
            .items_center()
            .gap_2()
            .child(icon(IconName::FindInFiles, ui.accent_text))
            .child(
                div()
                    .text_size(px(theme::TEXT_LG))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Find in Files")),
            );
        let close = ui::icon_button("close", IconName::Close, ui)
            .tooltip(ui::tooltip(tr("Close"), Some("Esc".into())))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close(cx)));
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .px_4()
            .pt_3()
            .pb_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(title)
                    .child(div().flex_1())
                    .child(self.render_status(ui))
                    .child(close),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().flex_1().min_w_0().mr_1().child(self.query.clone()))
                    .child(toggle(
                        "case",
                        IconName::CaseSensitive,
                        self.case_sensitive,
                        tr("Match Case"),
                        &ToggleCaseSensitive,
                        |this| &mut this.case_sensitive,
                        cx,
                    ))
                    .child(toggle(
                        "word",
                        IconName::WholeWord,
                        self.whole_word,
                        tr("Words"),
                        &ToggleWholeWord,
                        |this| &mut this.whole_word,
                        cx,
                    ))
                    .child(toggle(
                        "regex",
                        IconName::Regex,
                        self.regex,
                        tr("Regex"),
                        &ToggleRegex,
                        |this| &mut this.regex,
                        cx,
                    )),
            )
    }

    /// Status in the header: search in progress, how many matches were found, stopped at the limit.
    /// Errors and "no results" are shown large in place of the list.
    fn render_status(&self, ui: UiColors) -> AnyElement {
        let row = || {
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .max_w(px(STATUS_MAX_WIDTH))
                .whitespace_nowrap()
                .text_size(px(theme::TEXT_SM))
        };
        match &self.status {
            Status::Searching => {
                let (text, _) = status_text(&self.status, self.found);
                row()
                    .text_color(ui.text_muted)
                    .child(pulse(ui))
                    .child(text)
                    .into_any_element()
            }
            Status::Done(summary) if summary.truncated => row()
                .text_color(ui.warning)
                .child(icon(IconName::Warning, ui.warning).size(px(14.)))
                .child(status_text(&self.status, self.found).0)
                .into_any_element(),
            Status::Done(summary) if summary.matches > 0 => row()
                .text_color(ui.text_muted)
                .child(ui::badge(
                    trn(summary.matches, "{n} result", "{n} results"),
                    ui.accent_text,
                ))
                .child(trn(summary.files_matched, "in {n} file", "in {n} files"))
                .into_any_element(),
            _ => div().into_any_element(),
        }
    }

    /// The results list or, if there is nothing to show, a large explanation in the center.
    fn render_results(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        if let Some((name, title, detail, color)) = self.empty_state(ui) {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .px_8()
                .child(
                    div()
                        .size(px(44.))
                        .mb_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(ui::RADIUS_LG))
                        .bg(UiColors::tint(color, 0.12))
                        .child(icon(name, color).size(px(22.))),
                )
                .child(
                    div()
                        .text_size(px(theme::TEXT_LG))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.foreground)
                        .child(title),
                )
                .child(
                    div()
                        .max_w(px(560.))
                        .text_center()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .child(detail),
                )
                .into_any_element();
        }
        uniform_list(
            "project-search-results",
            self.rows.len(),
            cx.processor(|this, range: Range<usize>, window, cx| {
                range
                    .map(|index| this.render_row(index, window, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.scroll.clone())
        .size_full()
        .into_any_element()
    }

    /// Icon, title, explanation, and color of the empty list; `None` means show the list.
    fn empty_state(&self, ui: UiColors) -> Option<(IconName, String, String, gpui::Hsla)> {
        if !self.rows.is_empty() {
            return None;
        }
        let query = &self.last_query;
        Some(match &self.status {
            Status::NoRoot => (
                IconName::Folder,
                tr("No project folder").into(),
                trf(
                    "Open a folder with {0} to search across its files.",
                    &[&crate::base::keymap::shortcut("workspace::Open", "cmd-o")],
                ),
                ui.folder,
            ),
            Status::Idle => (
                IconName::FindInFiles,
                tr("Search across the project").into(),
                format!(
                    "{} {}",
                    tr("Type text to find it in every file, or a file’s name to open the file."),
                    trf(
                        "Match Case {0}, Words {1} and Regex {2} narrow the search; ↑↓ pick a result, {3} opens it.",
                        &[
                            &keymap::shortcut("project_search::ToggleCaseSensitive", "alt-cmd-c"),
                            &keymap::shortcut("project_search::ToggleWholeWord", "alt-cmd-w"),
                            &keymap::shortcut("project_search::ToggleRegex", "alt-cmd-r"),
                            &keymap::label(keymap::KeyOs::current(), "↵"),
                        ]
                    )
                ),
                ui.accent_text,
            ),
            Status::Searching => (
                IconName::Search,
                tr("Searching…").into(),
                trf("Looking for “{0}” in the project files.", &[query]),
                ui.text_muted,
            ),
            Status::Done(_) => (
                IconName::Search,
                trf("No results for “{0}”", &[query]),
                tr("Check the spelling or turn off Match Case, Words and Regex.").into(),
                ui.text_muted,
            ),
            Status::Error(message) => (
                IconName::Error,
                tr("Invalid regular expression").into(),
                message.clone(),
                ui.error,
            ),
        })
    }

    /// A row of the list; the rows of a file the user just expanded unfold into place.
    fn render_row(&mut self, index: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let unfold = self.disclosure.unfold(index, window);
        let row = self.render_row_content(index, window, cx);
        if unfold < 1. {
            motion::unfold_style(div().w_full().child(row), unfold).into_any_element()
        } else {
            row
        }
    }

    fn render_row_content(
        &mut self,
        index: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let row = div().id(index).w_full().h(px(ROW_HEIGHT)).px_1p5();
        let selected = self.selected == Some(index);
        // A selected row has the selection color; the others light up under the mouse.
        let pickable = move |content: gpui::Stateful<gpui::Div>| {
            content
                .size_full()
                .px_1p5()
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(ui::RADIUS_SM))
                .whitespace_nowrap()
                .when(selected, |content| content.bg(ui.list_selected))
                .when(!selected, |content| {
                    content.hover(move |style| style.bg(ui.hover))
                })
        };
        match self.rows[index] {
            Row::Heading(heading) => {
                let (label, count) = match heading {
                    Heading::Files => (tr("Files"), Some(self.named.total)),
                    Heading::Text => (tr("Text"), None),
                };
                div()
                    .w_full()
                    .h(px(ROW_HEIGHT))
                    .px(px(15.))
                    .pb(px(5.))
                    .flex()
                    .items_end()
                    .gap_1p5()
                    .child(ui::section_label(label, ui))
                    .children(count.map(|count| {
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(count.to_string())
                    }))
                    .into_any_element()
            }
            Row::NamedFile(hit) => {
                let hit = &self.named.hits[hit];
                let (name, name_positions, dir, dir_positions) =
                    split_named(&hit.path, &hit.positions);
                row.on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    this.select_row(index, cx);
                    if event.click_count() >= 2 {
                        this.open_selected(cx);
                    }
                }))
                .child(
                    pickable(div().id(("named", index)))
                        .child(div().flex_none().w(px(CHEVRON_WIDTH)))
                        .child(file_icon(&name, &ui).render().size(px(14.)))
                        .child(
                            div()
                                .flex_none()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ui.foreground)
                                .child(highlighted_text(name, &name_positions, ui.match_text)),
                        )
                        .when(!dir.is_empty(), |content| {
                            content.child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(highlighted_text(dir, &dir_positions, ui.match_text)),
                            )
                        }),
                )
                .into_any_element()
            }
            Row::MoreFiles => row
                .cursor_pointer()
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.expand_named(cx)))
                .child(
                    pickable(div().id(("more", index)))
                        .child(div().flex_none().w(px(CHEVRON_WIDTH)))
                        .child(icon(IconName::More, ui.dim).size(px(14.)))
                        .child(
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.text_muted)
                                .child(trn(self.named.more(), "{n} more file", "{n} more files")),
                        ),
                )
                .into_any_element(),
            Row::TextNote => {
                let note = match self.status {
                    Status::Done(_) => tr("No text matches"),
                    _ => tr("Searching…"),
                };
                div()
                    .w_full()
                    .h(px(ROW_HEIGHT))
                    .px(px(15.))
                    .flex()
                    .items_center()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(note)
                    .into_any_element()
            }
            Row::File(file) => {
                let matches = &self.results[file];
                let collapsed = self.collapsed.contains(&matches.path);
                let (name, dir) = split_path(&matches.path);
                let chevron = self.disclosure.chevron(&matches.path, !collapsed, window);
                row.cursor_pointer()
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_file(file, cx)),
                    )
                    .child(
                        div()
                            .id(("file", index))
                            .size_full()
                            .px_1p5()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .rounded(px(ui::RADIUS_SM))
                            .whitespace_nowrap()
                            .hover(move |style| style.bg(ui.hover))
                            .child(crate::base::icons::chevron(chevron, ui.dim).size(px(12.)))
                            .child(file_icon(&name, &ui).render().size(px(14.)))
                            .child(
                                div()
                                    .flex_none()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.foreground)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(dir),
                            )
                            .child(div().flex_1())
                            .child(ui::badge(match_count(matches).to_string(), ui.text_muted)),
                    )
                    .into_any_element()
            }
            Row::Line { file, line } => {
                let found = &self.results[file].lines[line];
                let (text, ranges) = display_text(found);
                // In the selected row, matches use the color of the current match, as in the
                // preview.
                let style = HighlightStyle {
                    background_color: Some(if selected {
                        ui.search_match_active
                    } else {
                        ui.search_match
                    }),
                    ..Default::default()
                };
                row.on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    this.select_row(index, cx);
                    if event.click_count() >= 2 {
                        this.open_selected(cx);
                    }
                }))
                .child(
                    div()
                        .id(("line", index))
                        .size_full()
                        .pl(px(LINE_INDENT))
                        .pr_2()
                        .flex()
                        .items_center()
                        .gap_3()
                        .rounded(px(ui::RADIUS_SM))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .font_family(theme::code_font())
                        .text_size(px(theme::TEXT_MD))
                        .when(selected, |line| line.bg(ui.list_selected))
                        .when(!selected, |line| {
                            line.hover(move |style| style.bg(ui.hover))
                        })
                        .child(
                            div()
                                .flex_none()
                                .w(px(LINE_NUMBER_WIDTH))
                                .flex()
                                .justify_end()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(if selected { ui.text_muted } else { ui.dim })
                                .child((found.line + 1).to_string()),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .text_color(ui.foreground)
                                .child(
                                    StyledText::new(text)
                                        .with_highlights(ranges.into_iter().map(|r| (r, style))),
                                ),
                        ),
                )
                .into_any_element()
            }
        }
    }

    /// Preview below the list: a header (file, line, match number) and a read-only editor.
    fn render_preview(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.preview.is_empty() {
            return None;
        }
        let ui = Theme::ui(cx);
        let selected = self.selected_match();
        let named = match self.selected_row() {
            Some(Row::NamedFile(hit)) => Some(PathBuf::from(&*self.named.hits[hit].path)),
            _ => None,
        };
        let path = match (selected, named, &self.preview.shown) {
            (Some((file, _)), _, _) => self.results[file].path.clone(),
            (None, Some(named), _) => named,
            (None, None, Some((path, _))) => path.clone(),
            (None, None, None) => self.preview.loading.clone().unwrap_or_default(),
        };
        let (name, dir) = split_path(&path);
        let line = selected.map(|(file, line)| self.results[file].lines[line].line + 1);
        let ordinal = selected.map(|(file, line)| match_ordinal(&self.results, file, line));
        let message = |text: SharedString, color| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(theme::TEXT_SM))
                .text_color(color)
                .child(text)
                .into_any_element()
        };
        let body = match (&self.preview.message, &self.preview.shown) {
            (Some((failed, text)), _) if *failed == path => message(text.clone(), ui.text_muted),
            (_, Some((shown, editor))) => div()
                .size_full()
                // While another file is being read, the previous one is shown dimmed.
                .when(*shown != path, |body| body.opacity(0.45))
                .child(editor.clone())
                .into_any_element(),
            _ => message(tr("Loading…").into(), ui.dim),
        };
        let header = div()
            .flex_none()
            .h(px(PREVIEW_HEADER_HEIGHT))
            .px_4()
            .flex()
            .items_center()
            .gap_2()
            .whitespace_nowrap()
            .text_size(px(theme::TEXT_SM))
            .child(file_icon(&name, &ui).render().size(px(14.)))
            .child(
                // The path on one line: the directory is dimmed, the name is brighter, the line
                // number is in the accent color.
                div()
                    .min_w_0()
                    .flex()
                    .overflow_hidden()
                    .when(!dir.is_empty(), |path| {
                        path.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(ui.dim)
                                .child(format!("{dir}/")),
                        )
                    })
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ui.foreground)
                            .child(name),
                    )
                    .children(line.map(|line| {
                        div()
                            .flex_none()
                            .text_color(ui.accent_text)
                            .child(format!(":{line}"))
                    })),
            )
            .child(div().flex_1())
            .children(ordinal.map(|ordinal| {
                div()
                    .flex_none()
                    .text_color(ui.dim)
                    .child(trf("{0} of {1}", &[&ordinal, &self.found.0]))
            }));
        Some(
            div()
                .flex_none()
                .h(relative(PREVIEW_HEIGHT))
                .flex()
                .flex_col()
                .border_t_1()
                .border_color(ui.divider)
                .bg(ui.input_background)
                .child(header)
                .child(
                    div()
                        .id("preview")
                        .flex_1()
                        .min_h_0()
                        .pt_0p5()
                        .pb_1()
                        // Double-clicking the preview opens the match in the editor.
                        .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                            if event.click_count() >= 2 {
                                this.open_selected(cx);
                            }
                        }))
                        .child(body),
                )
                .into_any_element(),
        )
    }

    fn render_footer(&self, ui: UiColors) -> impl IntoElement + use<> {
        let root = self
            .root
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned());
        div()
            .flex_none()
            .h(px(40.))
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .border_t_1()
            .border_color(ui.divider)
            .child(ui::hint_bar(
                &[
                    ("↑↓", tr("select")),
                    ("↵", tr("open")),
                    ("PgUp PgDn", tr("page")),
                    ("esc", tr("close")),
                ],
                ui,
            ))
            .children(root.map(|root| {
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(tr("in"))
                    .child(icon(IconName::Folder, ui.folder).size(px(13.)))
                    .child(div().text_color(ui.text_muted).child(root))
            }))
    }
}

impl Render for ProjectSearch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        self.last_query = single_line_label(&self.query.read(cx).text());
        let header = self.render_header(cx);
        let results = self.render_results(cx);
        let preview = self.render_preview(cx);
        ui::popover(ui)
            .key_context("ProjectSearch")
            .size_full()
            .flex()
            .flex_col()
            .on_action(
                cx.listener(|this, _: &SelectNextMatch, _, cx| this.select_match(true, 1, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SelectPreviousMatch, _, cx| this.select_match(false, 1, cx)),
            )
            .on_action(cx.listener(|this, _: &SelectNextPage, _, cx| {
                this.select_match(true, PAGE_MATCHES, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectPreviousPage, _, cx| {
                this.select_match(false, PAGE_MATCHES, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenMatch, _, cx| this.open_selected(cx)))
            .on_action(
                cx.listener(|_, _: &FocusEditor, _, cx| cx.emit(ProjectSearchEvent::FocusEditor)),
            )
            .on_action(cx.listener(|this, _: &Close, _, cx| this.close(cx)))
            .on_action(cx.listener(|this, _: &ToggleCaseSensitive, window, cx| {
                this.toggle_option(|this| &mut this.case_sensitive, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleWholeWord, window, cx| {
                this.toggle_option(|this| &mut this.whole_word, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleRegex, window, cx| {
                this.toggle_option(|this| &mut this.regex, window, cx)
            }))
            .child(header)
            .child(ui::divider(ui))
            .child(div().flex_1().min_h_0().py_1p5().child(results))
            .children(preview)
            .child(self.render_footer(ui))
    }
}

impl Focusable for ProjectSearch {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}

impl Drop for ProjectSearch {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.named.cancel.store(true, Ordering::Relaxed);
    }
}
