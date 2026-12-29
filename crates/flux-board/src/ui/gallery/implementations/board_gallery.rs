//! Core `BoardGallery` gpui view: lifecycle, public host API, reactive rebuilds, keyboard
//! navigation, focus handling, and top-level `Render`.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use flux_base::components::{RADIUS_MD, Segments};
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::input::{InputEvent, TextInput};
use flux_base::theme::Theme;
use gpui::prelude::*;
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, ListAlignment, ListState, Render,
    RenderImage, UniformListScrollHandle, Window, div, px,
};

use crate::api::gallery::{BoardSnapshotLoader, GalleryEvent, GalleryViewMode, SavedBoardSummary};
use crate::model::enums::gallery_project_filter::GalleryProjectFilter;
use crate::model::implementations::gallery_dates::now_unix_seconds;
use crate::model::implementations::gallery_filter::{
    build_search_entry, build_search_index, filter_and_sort_indexed,
};
use crate::model::implementations::gallery_layout::{
    DEFAULT_ROW_HEIGHT, clamp_row_height, pack_wall, step_wall_vertical,
};
use crate::model::structs::gallery_filters::GalleryFilters;
use crate::ui::gallery::enums::gallery_menu_kind::GalleryMenuKind;
use crate::ui::gallery::implementations::empty::render_empty_state;
use crate::ui::gallery::implementations::keys::{
    Cancel, Confirm, FocusSearch, OpenFullScreen, SelectDown, SelectFirst, SelectLast, SelectLeft,
    SelectRight, SelectUp, ZoomIn, ZoomOut, ZoomReset,
};
use crate::ui::gallery::structs::board_gallery::BoardGallery;
use crate::ui::gallery::structs::snapshot_cache::SnapshotCache;
use crate::ui::standalone::StandaloneHandoff;

const INITIAL_WALL_WIDTH: f32 = 960.;
const ZOOM_STEP: f32 = 32.;

impl EventEmitter<GalleryEvent> for BoardGallery {}

impl Focusable for BoardGallery {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BoardGallery {
    /// Creates a new board gallery view fed by `boards` and an optional lazy `loader`.
    pub fn new(
        boards: Vec<SavedBoardSummary>,
        loader: Option<Arc<dyn BoardSnapshotLoader>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search =
            cx.new(|cx| TextInput::new(tr("Search inside boards…"), cx).icon(IconName::Search));
        let viewer_title = cx.new(|cx| TextInput::new(tr("Board title"), cx).compact());
        let search_sub = cx.subscribe(&search, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Changed) {
                this.filters.query = input.read(cx).text();
                this.rebuild(cx);
            }
        });
        let release_sub = cx.on_release(|this: &mut Self, cx| {
            this.snapshots.release_all(cx);
        });
        let focus_handle = cx.focus_handle();
        let _ = window;
        let search_index = build_search_index(&boards);
        let origin_project_paths = collect_origin_paths(&boards);

        let mut gallery = Self {
            boards,
            search_index,
            origin_project_paths,
            filtered: Vec::new(),
            filters: GalleryFilters::default(),
            mode: GalleryViewMode::Wall,
            row_height: DEFAULT_ROW_HEIGHT,
            wall_width: Rc::new(Cell::new(INITIAL_WALL_WIDTH)),
            packed_width: INITIAL_WALL_WIDTH,
            wall_layout: Default::default(),
            wall_list: ListState::new(0, ListAlignment::Top, px(520.)),
            table_scroll: UniformListScrollHandle::new(),
            selected: None,
            motion: Default::default(),
            viewer_id: None,
            last_preview_open: None,
            viewer_title,
            editing_title: false,
            search,
            mode_segments: Rc::new(Segments::default()),
            slider_bounds: Rc::new(Cell::default()),
            slider_dragging: false,
            menu: None,
            undo: None,
            loader,
            snapshots: SnapshotCache::default(),
            now_override: None,
            current_project: None,
            focus_handle,
            _decode_tasks: Vec::new(),
            _subscriptions: vec![search_sub, release_sub],
        };
        gallery.rebuild(cx);
        gallery
    }

    /// Replaces the entire board list when storage 3.1 reloads or updates.
    pub fn set_boards(&mut self, boards: Vec<SavedBoardSummary>, cx: &mut Context<Self>) {
        let selected_id = self.selected_board_id();
        let anchor = self.current_wall_anchor_board();
        for board in &boards {
            if let Some(path) = &board.project_path {
                self.origin_project_paths
                    .insert(board.id.clone(), path.clone());
            }
        }
        self.search_index = build_search_index(&boards);
        self.boards = boards;
        self.rebuild_preserving_state(selected_id, anchor, cx);
    }

    /// Inserts or updates a single board summary by id.
    pub fn upsert_board(&mut self, board: SavedBoardSummary, cx: &mut Context<Self>) {
        let selected_id = self.selected_board_id();
        let anchor = self.current_wall_anchor_board();
        if let Some(path) = &board.project_path {
            self.origin_project_paths
                .insert(board.id.clone(), path.clone());
        }
        let entry = build_search_entry(&board);
        if let Some(pos) = self.boards.iter().position(|b| b.id == board.id) {
            self.boards[pos] = board;
            if pos < self.search_index.len() {
                self.search_index[pos] = entry;
            } else {
                self.search_index = build_search_index(&self.boards);
            }
        } else {
            self.boards.insert(0, board);
            self.search_index.insert(0, entry);
        }
        self.rebuild_preserving_state(selected_id, anchor, cx);
    }

    /// Removes a board by id from the displayed list.
    pub fn remove_board(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(pos) = self.boards.iter().position(|b| b.id == id) else {
            return;
        };
        let selected_id = self.selected_board_id();
        let anchor = self.current_wall_anchor_board();
        self.boards.remove(pos);
        if pos < self.search_index.len() {
            self.search_index.remove(pos);
        }
        if self.viewer_id.as_deref() == Some(id) {
            self.viewer_id = None;
            self.motion.borrow_mut().finish();
            self.editing_title = false;
        }
        self.rebuild_preserving_state(selected_id, anchor, cx);
    }

    /// Overrides the reference clock (Unix seconds) for deterministic date grouping in tests/scenarios.
    pub fn set_now_unix(&mut self, now_unix: i64, cx: &mut Context<Self>) {
        let selected_id = self.selected_board_id();
        let anchor = self.current_wall_anchor_board();
        self.now_override = Some(now_unix);
        self.rebuild_preserving_state(selected_id, anchor, cx);
    }

    /// Commits any pending deferred deletion immediately (e.g. before closing the gallery view).
    pub fn commit_pending_delete(&mut self, cx: &mut Context<Self>) {
        if let Some(undo) = self.undo.take() {
            cx.emit(GalleryEvent::CommitDelete { id: undo.board.id });
            cx.notify();
        }
    }

    /// Sets the active workspace project path (used when toggling scope back to project-local).
    pub fn set_current_project(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) {
        self.current_project = path;
        cx.notify();
    }

    /// Switches between Wall and List presentation modes.
    pub fn set_view_mode(&mut self, mode: GalleryViewMode, cx: &mut Context<Self>) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.menu = None;
        self.rebuild(cx);
    }

    /// Updates the target card height in Wall mode, preserving the current vertical scroll anchor.
    pub fn set_card_height(&mut self, height: f32, cx: &mut Context<Self>) {
        let next = clamp_row_height(height);
        if (next - self.row_height).abs() < 0.5 {
            return;
        }
        // A repack changes row numbers but keeps the filtered order. Anchor to the first
        // visible card and its offset before resetting the list's measured row heights.
        let mut top = self.wall_list.logical_scroll_top();
        let anchor = self.wall_anchor(top.item_ix);
        self.motion.borrow_mut().resize();
        self.row_height = next;
        self.repack_wall(None);
        if let Some((index, headers)) = anchor
            && let Some(&(row, _)) = self.wall_layout.card_positions.get(index)
        {
            top.item_ix = row.saturating_sub(headers);
            self.wall_list.scroll_to(top);
        }
        cx.notify();
    }

    /// Opens the inline quick-preview overlay for `id` and notifies the host (`MarkOpened`).
    pub fn open_preview(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pos) = self
            .filtered
            .iter()
            .position(|m| self.boards[m.board_index].id == id)
        else {
            return;
        };
        self.preview_at(pos, window, cx);
    }

    pub(in crate::ui::gallery) fn preview_at(
        &mut self,
        pos: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let board_index = self.filtered[pos].board_index;
        self.boards[board_index].opened_at_unix = Some(self.now_unix());
        let id = &self.boards[board_index].id;
        self.motion
            .borrow_mut()
            .open(pos, id, self.viewer_filtered_index());
        self.selected = Some(pos);
        self.viewer_id = Some(id.clone());
        self.last_preview_open = Some(Instant::now());
        self.editing_title = false;
        self.menu = None;
        window.focus(&self.focus_handle);
        cx.emit(GalleryEvent::MarkOpened { id: id.clone() });
        cx.notify();
    }

    /// Moves keyboard focus into the search input and selects any existing text.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.search.update(cx, |input, cx| input.select_all(cx));
        window.focus(&self.search.focus_handle(cx));
    }

    /// Clears all active filters and search text.
    pub fn clear_filters(&mut self, cx: &mut Context<Self>) {
        self.filters.clear();
        self.search.update(cx, |input, cx| input.set_text("", cx));
        self.menu = None;
        self.rebuild(cx);
    }

    /// Returns the currently filtered boards in display order and the index of `id`, so a
    /// [`StandaloneBoard`](crate::standalone::StandaloneBoard) shares the gallery's exact neighbor list.
    pub fn standalone_context(&self, id: &str) -> Option<(Vec<SavedBoardSummary>, usize)> {
        let index = self
            .filtered
            .iter()
            .position(|m| self.boards[m.board_index].id == id)?;
        let neighbors = self
            .filtered
            .iter()
            .map(|m| self.boards[m.board_index].clone())
            .collect();
        Some((neighbors, index))
    }

    /// Returns the lazy snapshot loader attached to this gallery so standalone view can share it.
    pub fn snapshot_loader(&self) -> Option<Arc<dyn BoardSnapshotLoader>> {
        self.loader.clone()
    }

    /// Captures the exact painted card or preview bounds and already-decoded snapshot for `id` so
    /// [`StandaloneBoard`](crate::standalone::StandaloneBoard) starts on frame 1 without flicker.
    pub fn standalone_handoff(&self, id: &str, dark_theme: bool) -> StandaloneHandoff {
        let idx = self
            .filtered
            .iter()
            .position(|m| self.boards[m.board_index].id == id);
        let from_preview = self.viewer_id.as_deref() == Some(id);
        let motion = self.motion.borrow();
        let preview_bounds = from_preview.then_some(motion.preview).flatten();
        let origin_bounds =
            preview_bounds.or_else(|| idx.and_then(|i| motion.visible.get(&i).copied()));
        let origin_radius = if preview_bounds.is_some() {
            13.
        } else {
            self.card_corner_radius()
        };
        drop(motion);
        let (snapshot, snapshot_high_res) = self.cached_snapshot(id, dark_theme);
        StandaloneHandoff {
            origin_bounds,
            origin_radius,
            snapshot,
            snapshot_high_res,
        }
    }

    /// Returns the best already-decoded snapshot image cached in the gallery for `id`.
    pub fn cached_snapshot(&self, id: &str, dark_theme: bool) -> (Option<Arc<RenderImage>>, bool) {
        let Some(key) = self
            .boards
            .iter()
            .find(|b| b.id == id)
            .and_then(|b| b.snapshot_key.as_deref())
        else {
            return (None, false);
        };
        self.snapshots.peek_decoded(key, dark_theme)
    }

    /// Returns a live paint-time lookup for `id`'s card rectangle and corner radius in the gallery
    /// so a closing full-screen view can glide smoothly back onto the card (even after scrolling).
    pub fn card_target_lookup(&self, id: &str) -> Option<crate::ui::standalone::TargetRectLookup> {
        let idx = self
            .filtered
            .iter()
            .position(|m| self.boards[m.board_index].id == id)?;
        let motion = self.motion.clone();
        let radius = self.card_corner_radius();
        Some(Rc::new(move || {
            motion
                .borrow()
                .visible
                .get(&idx)
                .copied()
                .map(|b| (b, radius))
        }))
    }

    fn card_corner_radius(&self) -> f32 {
        match self.mode {
            GalleryViewMode::Wall => RADIUS_MD + 1.,
            GalleryViewMode::List => 6.,
        }
    }

    /// Returns focus to the gallery after closing standalone mode, preserving all active filters,
    /// mode, and zoom while selecting and scrolling to `id` (the board last viewed in standalone).
    pub fn focus_board(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.viewer_id = None;
        self.motion.borrow_mut().finish();
        self.editing_title = false;
        self.menu = None;
        if let Some(pos) = self
            .filtered
            .iter()
            .position(|m| self.boards[m.board_index].id == id)
        {
            self.move_selection(pos, cx);
        }
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub(in crate::ui::gallery) fn clear_filters_and_focus(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_filters(cx);
        window.focus(&self.focus_handle);
    }

    pub(in crate::ui::gallery) fn clear_single_filter(
        &mut self,
        kind: GalleryMenuKind,
        cx: &mut Context<Self>,
    ) {
        match kind {
            GalleryMenuKind::Project => self.filters.project = GalleryProjectFilter::All,
            GalleryMenuKind::Category => self.filters.category = None,
            GalleryMenuKind::When => self.filters.when = None,
            GalleryMenuKind::Agent => self.filters.agent_id = None,
            _ => return,
        }
        self.menu = None;
        self.rebuild(cx);
    }

    pub(in crate::ui::gallery) fn now_unix(&self) -> i64 {
        self.now_override.unwrap_or_else(now_unix_seconds)
    }

    pub(in crate::ui::gallery) fn selected_board_id(&self) -> Option<String> {
        self.selected
            .and_then(|i| self.filtered.get(i))
            .and_then(|m| self.boards.get(m.board_index))
            .map(|b| b.id.clone())
    }

    pub(in crate::ui::gallery) fn rebuild(&mut self, cx: &mut Context<Self>) {
        let selected_id = self.selected_board_id();
        self.rebuild_with_options(selected_id, None, cx);
    }

    pub(in crate::ui::gallery) fn rebuild_preserving_state(
        &mut self,
        selected_id: Option<String>,
        anchor_board_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.rebuild_with_options(selected_id, anchor_board_id, cx);
    }

    fn rebuild_with_options(
        &mut self,
        selected_id: Option<String>,
        anchor_board_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.search_index.len() != self.boards.len() {
            self.search_index = build_search_index(&self.boards);
        }
        let now = self.now_unix();
        self.motion.borrow_mut().reset_wall();
        self.filtered = filter_and_sort_indexed(
            &self.boards,
            &self.search_index,
            &self.filters,
            self.mode,
            now,
        );
        self.selected = selected_id.and_then(|id| {
            self.filtered
                .iter()
                .position(|m| self.boards.get(m.board_index).is_some_and(|b| b.id == id))
        });
        if self.selected.is_none() && !self.filtered.is_empty() {
            self.selected = Some(0);
        }
        if let Some(viewer_id) = self.viewer_id.as_deref() {
            let still_visible = self.filtered.iter().any(|m| {
                self.boards
                    .get(m.board_index)
                    .is_some_and(|b| b.id == viewer_id)
            });
            if !still_visible {
                self.viewer_id = None;
                self.motion.borrow_mut().finish();
                self.editing_title = false;
            }
        }
        self.repack_wall(anchor_board_id);
        cx.notify();
    }

    fn repack_wall(&mut self, anchor_board_id: Option<String>) {
        let width = self.wall_width.get().max(260.);
        self.packed_width = width;
        self.wall_layout = pack_wall(
            &self.boards,
            &self.filtered,
            self.filters.sort,
            width,
            self.row_height,
            self.now_unix(),
        );
        self.wall_list.reset(self.wall_layout.rows.len());
        if let Some(id) = anchor_board_id
            && let Some(idx) = self
                .filtered
                .iter()
                .position(|m| self.boards.get(m.board_index).is_some_and(|b| b.id == id))
            && let Some(&(row_idx, _)) = self.wall_layout.card_positions.get(idx)
        {
            self.wall_list.scroll_to_reveal_item(row_idx);
        }
    }

    pub(in crate::ui::gallery) fn current_wall_anchor_board(&self) -> Option<String> {
        let (index, _) = self.wall_anchor(self.wall_list.logical_scroll_top().item_ix)?;
        let matched = self.filtered.get(index)?;
        Some(self.boards.get(matched.board_index)?.id.clone())
    }

    fn wall_anchor(&self, top: usize) -> Option<(usize, usize)> {
        self.wall_layout
            .rows
            .iter()
            .skip(top)
            .enumerate()
            .find_map(|(headers, row)| {
                if let crate::model::enums::gallery_wall_row::GalleryWallRow::CardLine {
                    items,
                    ..
                } = row
                {
                    items.first().map(|card| (card.filtered_index, headers))
                } else {
                    None
                }
            })
    }

    pub(in crate::ui::gallery) fn leave_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected.is_none() && !self.filtered.is_empty() {
            self.selected = Some(0);
        }
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub(in crate::ui::gallery) fn clear_or_leave_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.filters.query.is_empty() {
            self.search.update(cx, |input, cx| input.set_text("", cx));
            self.filters.query.clear();
            self.rebuild(cx);
        } else {
            window.focus(&self.focus_handle);
        }
    }

    pub(in crate::ui::gallery) fn move_selection(&mut self, next: usize, cx: &mut Context<Self>) {
        if self.filtered.is_empty() {
            return;
        }
        let clamped = next.min(self.filtered.len() - 1);
        self.selected = Some(clamped);
        match self.mode {
            GalleryViewMode::Wall => {
                if let Some(&(row_idx, _)) = self.wall_layout.card_positions.get(clamped) {
                    self.wall_list.scroll_to_reveal_item(row_idx);
                }
            }
            GalleryViewMode::List => self.reveal_list_index(clamped),
        }
        cx.notify();
    }

    fn on_select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            return self.step_menu(false, cx);
        }
        if self.viewer_id.is_some() || self.filtered.is_empty() {
            return;
        }
        let cur = self.selected.unwrap_or(0);
        let next = match self.mode {
            GalleryViewMode::Wall => step_wall_vertical(&self.wall_layout, cur, -1),
            GalleryViewMode::List => cur.saturating_sub(1),
        };
        self.move_selection(next, cx);
    }

    fn on_select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            return self.step_menu(true, cx);
        }
        if self.viewer_id.is_some() || self.filtered.is_empty() {
            return;
        }
        let cur = self.selected.unwrap_or(0);
        let next = match self.mode {
            GalleryViewMode::Wall => step_wall_vertical(&self.wall_layout, cur, 1),
            GalleryViewMode::List => (cur + 1).min(self.filtered.len() - 1),
        };
        self.move_selection(next, cx);
    }

    fn on_select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            return;
        }
        if self.viewer_id.is_some() {
            return self.step_viewer(-1, window, cx);
        }
        if !self.filtered.is_empty() {
            self.move_selection(self.selected.unwrap_or(0).saturating_sub(1), cx);
        }
    }

    fn on_select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            return;
        }
        if self.viewer_id.is_some() {
            return self.step_viewer(1, window, cx);
        }
        if !self.filtered.is_empty() {
            let next = (self.selected.unwrap_or(0) + 1).min(self.filtered.len() - 1);
            self.move_selection(next, cx);
        }
    }

    fn on_confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            return self.confirm_menu(window, cx);
        }
        if let Some(id) = self.viewer_id.clone() {
            cx.emit(GalleryEvent::OpenFullScreen { id });
            return;
        }
        if let Some(idx) = self.selected
            && idx < self.filtered.len()
        {
            self.preview_at(idx, window, cx);
        }
    }

    fn on_open_full_screen(&mut self, _: &OpenFullScreen, _: &mut Window, cx: &mut Context<Self>) {
        let id = self.viewer_id.clone().or_else(|| {
            let idx = self.selected?;
            self.filtered
                .get(idx)
                .map(|m| self.boards[m.board_index].id.clone())
        });
        if let Some(id) = id {
            cx.emit(GalleryEvent::OpenFullScreen { id });
        }
    }

    fn on_cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            return self.close_menu(cx);
        }
        if self.viewer_id.is_some() {
            return self.close_viewer(window, cx);
        }
        if self.filters.has_active_filters() {
            return self.clear_filters_and_focus(window, cx);
        }
        self.commit_pending_delete(cx);
        cx.emit(GalleryEvent::Close);
    }
}

fn collect_origin_paths(boards: &[SavedBoardSummary]) -> HashMap<String, PathBuf> {
    boards
        .iter()
        .filter_map(|b| Some((b.id.clone(), b.project_path.clone()?)))
        .collect()
}

impl Render for BoardGallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.snapshots.begin_render_pass();
        self.motion.borrow_mut().begin_frame(window);
        // Re-pack wall rows when the container width changed by more than 1 px (window resize).
        let measured = self.wall_width.get();
        if self.mode == GalleryViewMode::Wall
            && measured > 1.
            && (measured - self.packed_width).abs() > 1.
        {
            let anchor = self.current_wall_anchor_board();
            self.repack_wall(anchor);
        }

        let ui = Theme::ui(cx);
        let body = if self.filtered.is_empty() {
            render_empty_state(!self.boards.is_empty(), ui, cx).into_any_element()
        } else {
            match self.mode {
                GalleryViewMode::Wall => self.render_wall(window, cx).into_any_element(),
                GalleryViewMode::List => self.render_list(window, cx).into_any_element(),
            }
        };

        div()
            .id("board-gallery")
            .key_context("BoardGallery")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .bg(ui.editor)
            .text_color(ui.foreground)
            .font_family(flux_base::theme::ui_font())
            .overflow_hidden()
            .on_action(cx.listener(Self::on_select_up))
            .on_action(cx.listener(Self::on_select_down))
            .on_action(cx.listener(Self::on_select_left))
            .on_action(cx.listener(Self::on_select_right))
            .on_action(cx.listener(|this, _: &SelectFirst, _, cx| this.move_selection(0, cx)))
            .on_action(cx.listener(|this, _: &SelectLast, _, cx| {
                let last = this.filtered.len().saturating_sub(1);
                this.move_selection(last, cx);
            }))
            .on_action(cx.listener(Self::on_confirm))
            .on_action(cx.listener(Self::on_open_full_screen))
            .on_action(cx.listener(Self::on_cancel))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                this.focus_search(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| {
                if this.mode == GalleryViewMode::Wall {
                    this.set_card_height(this.row_height + ZOOM_STEP, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| {
                if this.mode == GalleryViewMode::Wall {
                    this.set_card_height(this.row_height - ZOOM_STEP, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ZoomReset, _, cx| {
                if this.mode == GalleryViewMode::Wall {
                    this.set_card_height(DEFAULT_ROW_HEIGHT, cx);
                }
            }))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .child(self.render_toolbar(cx))
                    .child(body),
            )
            .children(self.render_viewer(window, cx))
            .children(self.render_undo_banner(cx))
            .children(self.render_menu(cx))
    }
}
