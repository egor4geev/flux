use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use gpui::{App, Bounds, Pixels, Point, ScrollHandle, Window};

use crate::api::{BoardHostEvent, BoardNetworkView, SurfaceGeometry};
use crate::ui::panel::{
    BoardCommand, CachedSnapshot, CloseConfirm, FlingDrag, SaveForm, SplitDrag, StretchDrag,
};

use crate::{AnnotationDraft, BoardAnnotation, LogicalRect, Placement};

/// Host listener notified of geometry, placement, active board, and snapshot events.
pub type BoardHostCallback = Rc<dyn Fn(BoardHostEvent, &mut Window, &mut App)>;

/// Callback invoked by board UI controls to mutate the owning chat session's `Deck`.
pub type BoardCommandCallback = Rc<dyn Fn(BoardCommand, &mut Window, &mut App)>;

/// Callback notified when stage bounds change during layout or smooth resize transitions.
pub type StageResizeCallback = Rc<dyn Fn(&mut App)>;

/// Transient UI state for one chat tab's board view (geometry, gestures, menu, decoded snapshot).
pub struct BoardViewState {
    /// Destination measured at its final layout size throughout the transition.
    pub(in crate::ui::panel) card_bounds: Rc<Cell<Option<LogicalRect>>>,
    pub(in crate::ui::panel) last_placement: Placement,
    pub(in crate::ui::panel) recall_rect: Option<LogicalRect>,
    pub(in crate::ui::panel) transition: Option<(Instant, LogicalRect, bool)>,
    pub(in crate::ui::panel) progress: f32,
    pub(in crate::ui::panel) chat_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(in crate::ui::panel) stage_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(in crate::ui::panel) last_surface: Option<SurfaceGeometry>,
    /// Set by workspace when modals, pickers, file finder, or menus cover the window.
    pub(in crate::ui::panel) host_occluded: bool,
    /// Set by chat when a composer popup (picker menu or `@`/`/` suggestions) is on screen.
    pub(in crate::ui::panel) composer_occluded: bool,
    /// Enabled by workspace only when a real native webview is mounted beneath Flux.
    pub(in crate::ui::panel) native_cutout: bool,
    /// Host-confirmed gallery titles and scopes, indexed by this chat's board IDs.
    pub(in crate::ui::panel) saved: HashMap<String, (String, bool)>,
    pub(in crate::ui::panel) network: BoardNetworkView,
    pub(in crate::ui::panel) reveal_pending_url: bool,
    pub(in crate::ui::panel) close_confirm: Option<CloseConfirm>,
    pub(in crate::ui::panel) tabs_scroll: ScrollHandle,
    pub(in crate::ui::panel) last_scrolled_board: Option<String>,
    pub(in crate::ui::panel) preview_form: Option<super::preview_form::PreviewForm>,
    pub(in crate::ui::panel) save_form: Option<SaveForm>,
    pub(in crate::ui::panel) menu_open: bool,
    pub(in crate::ui::panel) menu_anchor: Option<Point<Pixels>>,
    pub(in crate::ui::panel) dragging_split: Option<SplitDrag>,
    pub(in crate::ui::panel) stretching: Option<StretchDrag>,
    pub(in crate::ui::panel) flinging: Option<FlingDrag>,
    pub(in crate::ui::panel) suppress_next_cover_click: bool,
    pub(in crate::ui::panel) decoded_snapshot: Option<CachedSnapshot>,
    /// Document identity while the user is marking its snapshot.
    pub(in crate::ui::panel) annotating: Option<(String, u64)>,
    /// Active pin waiting for note text input before being added to staged annotations.
    pub(in crate::ui::panel) highlight: Option<crate::LogicalRect>,
    pub(in crate::ui::panel) annotation_draft: Option<AnnotationDraft>,
    /// Staged user annotations anchored to board spots, sent explicitly via the chat composer.
    pub(in crate::ui::panel) annotations: Vec<BoardAnnotation>,
    pub(in crate::ui::panel) next_annotation_id: u64,
    pub(in crate::ui::panel) on_host_event: Option<BoardHostCallback>,
    /// Notifies the owning chat when stage bounds settle after a transition or layout shift.
    pub(in crate::ui::panel) on_stage_resize: Option<StageResizeCallback>,
}
