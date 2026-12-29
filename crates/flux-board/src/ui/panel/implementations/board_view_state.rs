use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, Bounds, Pixels, Point, RenderImage, Window};

use crate::api::{BoardHostEvent, BoardNetworkView, LogicalRect, SurfaceGeometry};
use crate::model::implementations::annotations::{
    MAX_STAGED_ANNOTATIONS, sanitize_annotation_text,
};
use crate::model::implementations::geometry::{
    FLING_START_DX, THUMBNAIL_HEIGHT, THUMBNAIL_WIDTH, clamp_side_fraction, should_dismiss_fling,
    stretch_preview,
};
use crate::ui::panel::structs::board_view_state::StageResizeCallback;
use crate::ui::panel::{
    BoardHostCallback, BoardViewState, CachedSnapshot, CloseConfirm, CloseConfirmReason, FlingDrag,
    SaveForm, SplitDrag, StretchDrag,
};
use crate::{AnnotationDraft, Board, BoardAnnotation, Deck, Placement, StretchTarget};

const BOARD_CORNER_RADIUS: f32 = 12.;

impl Default for BoardViewState {
    fn default() -> Self {
        Self {
            card_bounds: Rc::new(Cell::new(None)),
            last_placement: Placement::Hidden,
            recall_rect: None,
            transition: None,
            progress: 1.,
            chat_bounds: Rc::new(Cell::new(None)),
            stage_bounds: Rc::new(Cell::new(None)),
            last_surface: None,
            host_occluded: false,
            composer_occluded: false,
            native_cutout: false,
            saved: Default::default(),
            network: BoardNetworkView::default(),
            reveal_pending_url: false,
            close_confirm: None,
            tabs_scroll: gpui::ScrollHandle::new(),
            last_scrolled_board: None,
            preview_form: None,
            save_form: None,
            menu_open: false,
            menu_anchor: None,
            dragging_split: None,
            stretching: None,
            flinging: None,
            suppress_next_cover_click: false,
            decoded_snapshot: None,
            annotating: None,
            highlight: None,
            annotation_draft: None,
            annotations: Vec::new(),
            next_annotation_id: 1,
            on_host_event: None,
            on_stage_resize: None,
        }
    }
}

impl BoardViewState {
    pub fn set_host_callback(&mut self, callback: Option<BoardHostCallback>) {
        self.on_host_event = callback;
    }

    pub fn set_stage_resize_callback(&mut self, callback: Option<StageResizeCallback>) {
        self.on_stage_resize = callback;
    }

    pub(in crate::ui::panel) fn stage_resize_callback(&self) -> Option<StageResizeCallback> {
        self.on_stage_resize.clone()
    }

    pub fn set_host_occluded(&mut self, occluded: bool) -> bool {
        if self.host_occluded == occluded {
            return false;
        }
        self.host_occluded = occluded;
        true
    }

    pub fn set_composer_occluded(&mut self, occluded: bool) -> bool {
        if self.composer_occluded == occluded {
            return false;
        }
        self.composer_occluded = occluded;
        true
    }

    pub fn set_native_cutout(&mut self, enabled: bool) -> bool {
        if self.native_cutout == enabled {
            return false;
        }
        self.native_cutout = enabled;
        true
    }

    pub fn native_cutout(&self) -> bool {
        self.native_cutout
    }

    /// True whenever a chat-local or board-local overlay (composer popup, board menu, save form, or drag
    /// gesture) overlaps the stage.
    pub fn has_local_occlusion(&self) -> bool {
        self.composer_occluded
            || self.transition.is_some()
            || self.menu_open
            || self.preview_form.is_some()
            || self.save_form.is_some()
            || self.is_annotating()
            || self.dragging_split.is_some()
            || self.stretching.is_some()
            || self.flinging.as_ref().is_some_and(|f| f.active)
    }

    pub fn is_annotating(&self) -> bool {
        self.annotating.is_some()
    }

    pub fn is_annotating_id(&self, board_id: &str) -> bool {
        self.annotating
            .as_ref()
            .is_some_and(|(id, _)| id == board_id)
    }

    pub fn has_annotations_for(&self, board_id: &str) -> bool {
        self.annotations
            .iter()
            .any(|item| item.board_id == board_id)
            || self
                .annotation_draft
                .as_ref()
                .is_some_and(|draft| draft.board_id == board_id)
    }

    pub fn set_network_view(&mut self, view: BoardNetworkView) -> bool {
        if self.network == view {
            return false;
        }
        let prev_token = self.network.pending.as_ref().map(|p| p.token);
        let next_token = view.pending.as_ref().map(|p| p.token);
        if prev_token != next_token {
            self.reveal_pending_url = false;
        }
        self.network = view;
        true
    }

    pub fn network(&self) -> &BoardNetworkView {
        &self.network
    }

    pub fn has_pending_network_for(&self, board_id: &str) -> bool {
        self.network.has_pending_for(board_id)
    }

    pub fn toggle_reveal_pending_url(&mut self) {
        self.reveal_pending_url = !self.reveal_pending_url;
    }

    pub(in crate::ui::panel) fn reveal_pending_url(&self) -> bool {
        self.reveal_pending_url
    }

    pub fn begin_close_confirm(
        &mut self,
        board_id: String,
        title: String,
        reason: CloseConfirmReason,
    ) {
        self.close_menu();
        self.close_confirm = Some(CloseConfirm {
            board_id,
            title,
            reason,
        });
    }

    pub fn close_confirm(&self) -> Option<&CloseConfirm> {
        self.close_confirm.as_ref()
    }

    pub fn take_close_confirm(&mut self) -> Option<CloseConfirm> {
        self.close_confirm.take()
    }

    pub fn cancel_close_confirm(&mut self) -> bool {
        self.close_confirm.take().is_some()
    }

    pub fn scroll_active_tab_into_view(&mut self, deck: &Deck) {
        let current_id = deck.current().map(|b| b.id());
        if self.last_scrolled_board.as_deref() == current_id {
            return;
        }
        self.last_scrolled_board = current_id.map(str::to_owned);
        if let Some(id) = current_id
            && let Some(idx) = deck.boards().iter().position(|b| b.id() == id)
        {
            self.tabs_scroll.scroll_to_item(idx);
        }
    }

    pub fn annotating_board(&self, board: &Board) -> bool {
        self.annotating
            .as_ref()
            .is_some_and(|(id, rev)| id == board.id() && *rev == board.revision())
    }

    pub fn begin_annotation(&mut self, board: &Board) {
        self.annotating = Some((board.id().to_owned(), board.revision()));
        self.annotation_draft = None;
    }

    pub fn end_annotation(&mut self) {
        self.highlight = None;
        self.annotating = None;
        self.annotation_draft = None;
    }

    pub fn highlight_element(&mut self, payload: &str, x: f32, y: f32) -> bool {
        let rect = crate::model::implementations::annotations::element_rect(payload, x, y);
        if self.highlight == rect {
            return false;
        }
        self.highlight = rect;
        true
    }

    pub fn annotation_draft(&self) -> Option<&AnnotationDraft> {
        self.annotation_draft.as_ref()
    }

    pub fn set_annotation_draft(&mut self, draft: Option<AnnotationDraft>) {
        if draft.is_none() {
            self.highlight = None;
        }
        self.annotation_draft = draft;
    }

    pub fn annotations(&self) -> &[BoardAnnotation] {
        &self.annotations
    }

    pub fn add_annotation(
        &mut self,
        board_id: String,
        board_title: String,
        x: f32,
        y: f32,
        raw_text: &str,
    ) -> Option<BoardAnnotation> {
        if self.annotations.len() >= MAX_STAGED_ANNOTATIONS {
            return None;
        }
        let text = sanitize_annotation_text(raw_text)?;
        let id = self.next_annotation_id;
        self.next_annotation_id += 1;
        let draft = self
            .annotation_draft
            .as_ref()
            .filter(|d| d.board_id == board_id && d.x == x && d.y == y);
        let note = BoardAnnotation {
            element: draft.and_then(|d| d.element.clone()),
            screenshot: draft.and_then(|d| d.screenshot.clone()),
            id,
            board_id,
            board_title,
            x: x.clamp(0., 1.),
            y: y.clamp(0., 1.),
            text,
        };
        self.highlight = None;
        self.annotations.push(note.clone());
        self.annotation_draft = None;
        Some(note)
    }

    pub fn remove_annotation(&mut self, id: u64) -> bool {
        let before = self.annotations.len();
        self.annotations.retain(|item| item.id != id);
        self.annotations.len() != before
    }

    pub fn remove_annotations_for_board(&mut self, board_id: &str) -> bool {
        if self
            .annotation_draft
            .as_ref()
            .is_some_and(|draft| draft.board_id == board_id)
        {
            self.annotation_draft = None;
        }
        let before = self.annotations.len();
        self.annotations.retain(|item| item.board_id != board_id);
        self.annotations.len() != before
    }

    pub fn take_annotations(&mut self) -> Vec<BoardAnnotation> {
        self.end_annotation();
        std::mem::take(&mut self.annotations)
    }

    /// True whenever a workspace modal/popup or board/composer menu or gesture overlaps the stage.
    pub fn is_occluded(&self) -> bool {
        self.host_occluded || self.has_local_occlusion()
    }

    /// Only confirmed saves affect the tab, thumbnail and bookmark.
    pub fn set_saved(&mut self, board_id: &str, saved: Option<(String, bool)>) -> bool {
        if self.saved.get(board_id) == saved.as_ref() {
            return false;
        }
        if let Some(saved) = saved {
            self.saved.insert(board_id.to_owned(), saved);
        } else {
            self.saved.remove(board_id);
        }
        true
    }

    pub(in crate::ui::panel) fn display_title<'a>(&'a self, board: &'a Board) -> &'a str {
        self.saved
            .get(board.id())
            .map_or(board.title(), |(title, _)| title)
    }

    pub fn save_board_id(&self) -> Option<&str> {
        self.save_form.as_ref().map(|form| form.board_id.as_str())
    }

    pub fn begin_save(&mut self, board_id: String, title: &str, window: &mut Window, cx: &mut App) {
        self.close_menu();
        let saved = self.saved.get(&board_id);
        self.save_form = Some(SaveForm::new(board_id, title, saved, window, cx));
    }

    pub fn set_save_scope(&mut self, shared: bool, window: &mut Window, cx: &App) {
        if let Some(form) = &mut self.save_form {
            form.set_scope(shared, window, cx);
        }
    }

    /// A missing title means cancellation, including when a different board took the stage.
    pub fn finish_save(&mut self, original_title: Option<&str>, window: &mut Window, cx: &mut App) {
        let Some(form) = self.save_form.take() else {
            return;
        };
        form.restore_focus(window, cx);
        if let Some(original) = original_title {
            self.emit_host_event(form.request(original, cx), window, cx);
        }
    }

    pub fn is_menu_open(&self) -> bool {
        self.menu_open
    }

    pub fn menu_anchor(&self) -> Option<Point<Pixels>> {
        self.menu_anchor
    }

    pub fn toggle_menu(&mut self, anchor: Option<Point<Pixels>>) {
        if self.menu_open {
            self.menu_open = false;
            self.menu_anchor = None;
        } else {
            self.menu_open = true;
            self.menu_anchor = anchor;
        }
    }

    pub fn open_menu(&mut self, anchor: Option<Point<Pixels>>) {
        self.menu_open = true;
        self.menu_anchor = anchor;
    }

    pub fn close_menu(&mut self) -> bool {
        if self.menu_open {
            self.menu_open = false;
            self.menu_anchor = None;
            true
        } else {
            false
        }
    }

    pub fn chat_bounds_cell(&self) -> Rc<Cell<Option<Bounds<Pixels>>>> {
        self.chat_bounds.clone()
    }

    pub fn stage_bounds_cell(&self) -> Rc<Cell<Option<Bounds<Pixels>>>> {
        self.stage_bounds.clone()
    }

    pub fn chat_size(&self) -> (f32, f32) {
        self.chat_bounds
            .get()
            .map(|b| (f32::from(b.size.width), f32::from(b.size.height)))
            .filter(|(w, h)| *w > 1. && *h > 1.)
            .unwrap_or((1000., 700.))
    }

    pub fn last_surface(&self) -> Option<&SurfaceGeometry> {
        self.last_surface.as_ref()
    }

    pub fn dragging_split(&self) -> Option<SplitDrag> {
        self.dragging_split
    }

    pub fn stretching(&self) -> Option<StretchDrag> {
        self.stretching
    }

    pub fn flinging(&self) -> Option<FlingDrag> {
        self.flinging
    }

    pub fn has_active_gesture(&self) -> bool {
        self.dragging_split.is_some() || self.stretching.is_some() || self.flinging.is_some()
    }

    pub fn cancel_gestures(&mut self) {
        self.dragging_split = None;
        self.stretching = None;
        self.flinging = None;
        self.suppress_next_cover_click = false;
    }

    pub fn decoded_image_for(&self, board: &Board) -> Option<Arc<RenderImage>> {
        self.decoded_snapshot
            .as_ref()
            .filter(|c| {
                board
                    .snapshot()
                    .is_some_and(|png| c.matches(board.id(), board.revision(), png))
            })
            .map(|c| c.image.clone())
    }

    pub fn snapshot_size_for(&self, board: &Board) -> Option<(u32, u32)> {
        let size = self.decoded_image_for(board)?.size(0);
        Some((size.width.into(), size.height.into()))
    }

    /// Ensures the current board's PNG snapshot is decoded into a GPU `RenderImage`, releasing any
    /// stale image from the sprite atlas.
    pub fn sync_snapshot(&mut self, deck: &Deck, cx: &mut App) {
        let entry = deck.current().and_then(|board| {
            Some((
                board.id().to_string(),
                board.revision(),
                board.snapshot()?.clone(),
            ))
        });
        self.sync_snapshot_entry(entry, cx);
    }

    /// Decodes `entry = Some((board_id, revision, png))` without borrowing `Deck` across `cx`.
    pub fn sync_snapshot_entry(&mut self, entry: Option<(String, u64, Arc<[u8]>)>, cx: &mut App) {
        let Some((board_id, revision, bytes)) = entry else {
            self.release_images(cx);
            return;
        };
        let already = self
            .decoded_snapshot
            .as_ref()
            .is_some_and(|c| c.matches(&board_id, revision, &bytes));
        if already {
            return;
        }
        self.release_images(cx);
        if let Some(image) = decode_png(&bytes) {
            self.decoded_snapshot = Some(CachedSnapshot {
                board_id,
                revision,
                source: bytes,
                image,
            });
        }
    }

    /// Drops cached GPU snapshot textures when the chat tab closes.
    pub fn release_images(&mut self, cx: &mut App) {
        if let Some(cached) = self.decoded_snapshot.take() {
            cx.drop_image(cached.image, None);
        }
    }

    /// Builds the current logical-pixel stage geometry for the workspace native-page host.
    pub fn compute_surface_geometry(&self, deck: &Deck) -> SurfaceGeometry {
        let current = deck.current();
        let rect = if deck.is_open() && current.is_some() {
            self.stage_bounds
                .get()
                .map(LogicalRect::from_gpui)
                .filter(|r| !r.is_empty())
        } else {
            None
        };
        let live_wanted =
            deck.is_open() && current.is_some() && !self.is_occluded() && rect.is_some();
        SurfaceGeometry {
            board_id: current.map(|b| b.id().to_string()),
            revision: current.map_or(0, Board::revision),
            placement: deck.placement(),
            rect,
            corner_radius: BOARD_CORNER_RADIUS,
            live_wanted,
            page_ready: current.is_some_and(Board::is_ready),
        }
    }

    /// Reports stage geometry to the host only when coordinates, board, or live eligibility change.
    pub fn emit_surface_if_changed(
        &mut self,
        next: SurfaceGeometry,
        window: &mut Window,
        cx: &mut App,
    ) {
        let unchanged = self
            .last_surface
            .as_ref()
            .is_some_and(|prev| prev.approx_eq(&next));
        if unchanged {
            return;
        }
        self.last_surface = Some(next.clone());
        self.emit_host_event(BoardHostEvent::SurfaceChanged(next), window, cx);
    }

    pub fn emit_host_event(&self, event: BoardHostEvent, window: &mut Window, cx: &mut App) {
        if let Some(cb) = &self.on_host_event {
            cb(event, window, cx);
        }
    }

    pub fn request_snapshot_for(
        &self,
        board_id: String,
        revision: u64,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (width, height) = self
            .stage_bounds
            .get()
            .map(LogicalRect::from_gpui)
            .filter(|r| !r.is_empty())
            .map(LogicalRect::size_u32)
            .unwrap_or((640, 440));
        self.emit_host_event(
            BoardHostEvent::SnapshotRequested {
                board_id,
                revision,
                width,
                height,
            },
            window,
            cx,
        );
    }

    pub fn begin_split(&mut self) {
        self.dragging_split = Some(SplitDrag);
    }

    pub fn update_split(&self, pos: Point<Pixels>) -> Option<f32> {
        self.dragging_split?;
        let bounds = self.chat_bounds.get()?;
        let width = f32::from(bounds.size.width).max(1.);
        let right = f32::from(bounds.origin.x) + width;
        Some(clamp_side_fraction((right - f32::from(pos.x) - 5.) / width))
    }

    pub fn end_split(&mut self) -> bool {
        self.dragging_split.take().is_some()
    }

    pub fn begin_stretch(&mut self, start_x: f32, start_y: f32, deck: &Deck) {
        let Some(bounds) = self.chat_bounds.get() else {
            return;
        };
        let chat_right = f32::from(bounds.origin.x) + f32::from(bounds.size.width);
        let chat_top = f32::from(bounds.origin.y);
        let card_left = chat_right - 12. - THUMBNAIL_WIDTH;
        let card_bottom = chat_top + 12. + THUMBNAIL_HEIGHT;
        self.stretching = Some(StretchDrag {
            offset_x: start_x - card_left,
            offset_y: start_y - card_bottom,
            card_width: THUMBNAIL_WIDTH,
            card_height: THUMBNAIL_HEIGHT,
            target: StretchTarget {
                placement: Placement::Thumbnail,
                side_fraction: deck.side_fraction(),
            },
        });
    }

    pub fn update_stretch(&mut self, pos: Point<Pixels>, deck: &Deck) -> bool {
        let Some(bounds) = self.chat_bounds.get() else {
            return false;
        };
        let Some(drag) = self.stretching.as_mut() else {
            return false;
        };
        let chat_w = f32::from(bounds.size.width).max(1.);
        let chat_h = f32::from(bounds.size.height).max(1.);
        let chat_right = f32::from(bounds.origin.x) + chat_w;
        let chat_top = f32::from(bounds.origin.y);
        let max_w = (chat_w - 24.).max(THUMBNAIL_WIDTH);
        let max_h = (chat_h - 24.).max(THUMBNAIL_HEIGHT);
        drag.card_width =
            (chat_right - 12. - (f32::from(pos.x) - drag.offset_x)).clamp(THUMBNAIL_WIDTH, max_w);
        drag.card_height =
            (f32::from(pos.y) - drag.offset_y - chat_top - 12.).clamp(THUMBNAIL_HEIGHT, max_h);
        let wide = chat_w >= crate::WIDE_CHAT_THRESHOLD;
        drag.target = stretch_preview(
            chat_w,
            chat_h,
            drag.card_width,
            drag.card_height,
            deck.open_placement(wide),
            deck.side_fraction(),
        );
        true
    }

    pub fn end_stretch(&mut self) -> Option<StretchTarget> {
        self.stretching.take().map(|d| d.target)
    }

    pub fn begin_fling(&mut self, start_x: f32) {
        self.suppress_next_cover_click = false;
        self.flinging = Some(FlingDrag {
            start_x,
            dx: 0.,
            active: false,
        });
    }

    pub fn update_fling(&mut self, x: f32) -> bool {
        let Some(drag) = self.flinging.as_mut() else {
            return false;
        };
        let dx = (x - drag.start_x).max(0.);
        if !drag.active && dx < FLING_START_DX {
            return false;
        }
        drag.active = true;
        drag.dx = dx;
        true
    }

    /// Ends a fling gesture: `Some(true)` = dismiss, `Some(false)` = spring back, `None` = click.
    pub fn end_fling(&mut self) -> Option<bool> {
        let drag = self.flinging.take()?;
        if !drag.active {
            return None;
        }
        self.suppress_next_cover_click = true;
        Some(should_dismiss_fling(drag.dx))
    }

    pub fn take_suppress_cover_click(&mut self) -> bool {
        std::mem::take(&mut self.suppress_next_cover_click)
    }
}

/// Decodes PNG bytes into a GPUI BGRA `RenderImage` without panicking on corrupt input.
impl CachedSnapshot {
    fn matches(&self, id: &str, revision: u64, source: &Arc<[u8]>) -> bool {
        self.board_id == id && self.revision == revision && Arc::ptr_eq(&self.source, source)
    }
}

fn decode_png(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let mut rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
    // GPUI expects BGRA pixel order inside `RenderImage`.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::SurfaceMode;
    use flux_web::Document;
    use gpui::{point, px, size};
    use serde_json::json;

    #[test]
    fn resize_replaces_cached_snapshot_without_a_document_change() {
        let mut deck = ready_open_deck();
        let mut state = BoardViewState::default();
        let source: Arc<[u8]> = Arc::from([1u8]);
        assert!(deck.set_snapshot("tasks", 1, source.clone()));
        state.decoded_snapshot = Some(CachedSnapshot {
            board_id: "tasks".into(),
            revision: 1,
            source,
            image: Arc::new(RenderImage::new(vec![image::Frame::new(
                image::RgbaImage::new(1, 1),
            )])),
        });
        assert_eq!(
            state.snapshot_size_for(deck.current().unwrap()),
            Some((1, 1))
        );
        assert!(state.decoded_image_for(deck.current().unwrap()).is_some());
        assert!(deck.set_snapshot("tasks", 1, Arc::from([2u8])));
        assert!(state.decoded_image_for(deck.current().unwrap()).is_none());
        assert_eq!(state.snapshot_size_for(deck.current().unwrap()), None);
    }

    fn ready_open_deck() -> Deck {
        let mut deck = Deck::default();
        let doc = Document::new("<p>Hi</p>".into(), json!({})).unwrap();
        deck.show("tasks".into(), "Tasks".into(), doc, true, true)
            .unwrap();
        deck.set_ready("tasks", 1, true);
        deck
    }

    fn state_with_stage() -> BoardViewState {
        let state = BoardViewState::default();
        state.chat_bounds_cell().set(Some(Bounds::new(
            point(px(0.), px(0.)),
            size(px(1000.), px(700.)),
        )));
        state.stage_bounds_cell().set(Some(Bounds::new(
            point(px(500.), px(60.)),
            size(px(480.), px(600.)),
        )));
        state
    }

    #[test]
    fn bookmark_tracks_confirmed_title_and_scope_per_board_without_changing_the_deck() {
        let deck = ready_open_deck();
        let board = deck.current().unwrap();
        let mut state = BoardViewState::default();
        assert!(!state.set_saved("tasks", None));
        assert!(state.set_saved("other", Some(("Other".into(), true))));
        assert_eq!(state.display_title(board), "Tasks");
        let project = Some(("План".to_owned(), false));
        assert!(state.set_saved("tasks", project.clone()));
        assert!(!state.set_saved("tasks", project));
        assert_eq!(state.display_title(board), "План");
        assert_eq!(board.title(), "Tasks");
        assert!(state.set_saved("tasks", Some(("План".into(), true))));
        assert!(state.set_saved("tasks", Some(("Updated".into(), true))));
        assert_eq!(state.display_title(board), "Updated");
        assert!(state.set_saved("tasks", None));
        assert_eq!(state.display_title(board), "Tasks");
        assert!(state.saved.contains_key("other"));
    }

    #[test]
    fn overlays_and_gestures_disable_live_surface_and_cutout() {
        let deck = ready_open_deck();
        let mut state = state_with_stage();
        state.set_native_cutout(true);

        let clear = state.compute_surface_geometry(&deck);
        assert!(clear.live_wanted);
        assert_eq!(clear.surface_mode(true), SurfaceMode::Live);

        // Board placement menu over the stage.
        state.open_menu(None);
        let menu = state.compute_surface_geometry(&deck);
        assert!(!menu.live_wanted);
        assert_eq!(menu.surface_mode(true), SurfaceMode::SnapshotFallback);
        assert!(state.has_local_occlusion());
        state.close_menu();

        // Composer picker menu or `@`/`/` suggestions popup.
        assert!(state.set_composer_occluded(true));
        let composer = state.compute_surface_geometry(&deck);
        assert!(!composer.live_wanted);
        assert_eq!(composer.surface_mode(true), SurfaceMode::SnapshotFallback);
        assert!(state.has_local_occlusion());
        assert!(state.set_composer_occluded(false));

        // Split handle drag.
        state.begin_split();
        assert!(!state.compute_surface_geometry(&deck).live_wanted);
        assert!(state.end_split());

        // Host modal / over / tab menu / journal / notification card / drag.
        assert!(state.set_host_occluded(true));
        assert!(!state.compute_surface_geometry(&deck).live_wanted);
        assert!(!state.has_local_occlusion());
        assert!(state.set_host_occluded(false));

        // Back to live once all overlays clear.
        assert!(state.compute_surface_geometry(&deck).live_wanted);
    }

    #[test]
    fn annotation_target_expires_on_document_change_without_losing_the_bookmark() {
        let mut deck = ready_open_deck();
        let mut state = state_with_stage();
        state.set_saved("tasks", Some(("Pinned".into(), true)));
        state.begin_annotation(deck.current().unwrap());
        deck.update("tasks", json!({"changed": true})).unwrap();
        assert!(!state.annotating_board(deck.current().unwrap()));
        state.end_annotation();
        assert_eq!(state.display_title(deck.current().unwrap()), "Pinned");
        assert!(state.annotations().is_empty());
    }

    #[test]
    fn annotation_mode_hides_live_surface_and_tracks_staged_notes() {
        let deck = ready_open_deck();
        let mut state = state_with_stage();
        state.set_native_cutout(true);

        state.begin_annotation(deck.current().unwrap());
        assert!(state.annotating_board(deck.current().unwrap()));
        let geo = state.compute_surface_geometry(&deck);
        assert!(!geo.live_wanted);
        assert_eq!(geo.surface_mode(true), SurfaceMode::SnapshotFallback);
        assert!(state.has_local_occlusion());

        // Rejects empty text, clamps coordinates, keeps board binding.
        assert!(
            state
                .add_annotation("tasks".into(), "Tasks".into(), 0.4, 0.5, "   ")
                .is_none()
        );
        let note = state
            .add_annotation("tasks".into(), "Tasks".into(), 1.5, -0.2, "  Fix spacing ")
            .unwrap();
        assert_eq!(note.x, 1.0);
        assert_eq!(note.y, 0.0);
        assert_eq!(note.text, "Fix spacing");
        assert_eq!(state.annotations().len(), 1);

        // Removing another board leaves this note intact; removing its board clears it.
        assert!(!state.remove_annotations_for_board("other"));
        assert!(state.remove_annotations_for_board("tasks"));
        assert!(state.annotations().is_empty());

        // Exiting annotation mode clears draft and restores live surface.
        state.set_annotation_draft(Some(AnnotationDraft {
            element: None,
            screenshot: None,
            board_id: "tasks".into(),
            board_title: "Tasks".into(),
            x: 0.2,
            y: 0.3,
        }));
        state.end_annotation();
        assert!(state.annotation_draft().is_none());
        assert!(state.compute_surface_geometry(&deck).live_wanted);
    }

    #[test]
    fn network_view_preserves_reveal_for_same_token_and_resets_for_new_request() {
        let mut state = BoardViewState::default();
        let req = |token, allow_ready| BoardNetworkView {
            board_id: Some("fx".into()),
            pending: Some(crate::api::PendingNetworkRequest {
                token,
                host: "api.example.com".into(),
                safe_url: "https://api.example.com/v1?key=…".into(),
                full_url: "https://api.example.com/v1?key=dummy".into(),
                has_hidden_query: true,
                allow_ready,
            }),
            panel_open: true,
            ..Default::default()
        };
        assert!(state.set_network_view(req(1, false)));
        assert!(state.has_pending_network_for("fx"));
        assert!(!state.has_pending_network_for("other"));
        state.toggle_reveal_pending_url();
        assert!(state.reveal_pending_url());
        // Cooldown finishing for the same request keeps full URL visible.
        assert!(state.set_network_view(req(1, true)));
        assert!(state.reveal_pending_url());
        // A new request token resets the reveal toggle back to redacted.
        assert!(state.set_network_view(req(2, false)));
        assert!(!state.reveal_pending_url());
    }

    #[test]
    fn close_confirm_closes_menu_and_clears_cleanly() {
        let mut state = BoardViewState::default();
        state.open_menu(None);
        state.begin_close_confirm("fx".into(), "FX".into(), CloseConfirmReason::PendingNetwork);
        assert!(!state.is_menu_open());
        assert_eq!(
            state.close_confirm().map(|c| c.board_id.as_str()),
            Some("fx")
        );
        assert!(state.cancel_close_confirm());
        assert!(state.close_confirm().is_none());
        state.begin_close_confirm(
            "fx".into(),
            "FX".into(),
            CloseConfirmReason::PendingQuestion,
        );
        assert_eq!(
            state.take_close_confirm().map(|c| c.title),
            Some("FX".into())
        );
        assert!(state.close_confirm().is_none());
    }
}
