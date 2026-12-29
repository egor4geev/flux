use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use flux_base::components::Segments;
use flux_base::input::TextInput;
use gpui::{
    Bounds, Entity, FocusHandle, ListState, Pixels, Subscription, Task, UniformListScrollHandle,
};

use crate::api::gallery::{BoardSnapshotLoader, GalleryViewMode, SavedBoardSummary};
use crate::model::structs::gallery_filters::GalleryFilters;
use crate::model::structs::gallery_match::GalleryMatch;
use crate::model::structs::gallery_search_entry::GallerySearchEntry;
use crate::model::structs::gallery_wall_layout::GalleryWallLayout;
use crate::ui::gallery::structs::gallery_menu_state::GalleryMenuState;
use crate::ui::gallery::structs::gallery_motion::GalleryMotion;
use crate::ui::gallery::structs::gallery_undo_banner::GalleryUndoBanner;
use crate::ui::gallery::structs::snapshot_cache::SnapshotCache;

/// Saved boards gallery view: filter toolbar, virtualized justified card wall, virtualized
/// sortable table list, inline quick-preview overlay, and lazy snapshot decoding.
pub struct BoardGallery {
    pub(in crate::ui::gallery) boards: Vec<SavedBoardSummary>,
    pub(in crate::ui::gallery) search_index: Vec<GallerySearchEntry>,
    pub(in crate::ui::gallery) origin_project_paths: HashMap<String, PathBuf>,
    pub(in crate::ui::gallery) filtered: Vec<GalleryMatch>,
    pub(in crate::ui::gallery) filters: GalleryFilters,
    pub(in crate::ui::gallery) mode: GalleryViewMode,
    pub(in crate::ui::gallery) row_height: f32,
    pub(in crate::ui::gallery) wall_width: Rc<Cell<f32>>,
    pub(in crate::ui::gallery) packed_width: f32,
    pub(in crate::ui::gallery) wall_layout: GalleryWallLayout,
    pub(in crate::ui::gallery) wall_list: ListState,
    pub(in crate::ui::gallery) table_scroll: UniformListScrollHandle,
    pub(in crate::ui::gallery) selected: Option<usize>,
    pub(in crate::ui::gallery) motion: Rc<RefCell<GalleryMotion>>,
    pub(in crate::ui::gallery) viewer_id: Option<String>,
    pub(in crate::ui::gallery) last_preview_open: Option<Instant>,
    pub(in crate::ui::gallery) viewer_title: Entity<TextInput>,
    pub(in crate::ui::gallery) editing_title: bool,
    pub(in crate::ui::gallery) search: Entity<TextInput>,
    pub(in crate::ui::gallery) mode_segments: Rc<Segments>,
    pub(in crate::ui::gallery) slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(in crate::ui::gallery) slider_dragging: bool,
    pub(in crate::ui::gallery) menu: Option<GalleryMenuState>,
    pub(in crate::ui::gallery) undo: Option<GalleryUndoBanner>,
    pub(in crate::ui::gallery) loader: Option<Arc<dyn BoardSnapshotLoader>>,
    pub(in crate::ui::gallery) snapshots: SnapshotCache,
    pub(in crate::ui::gallery) now_override: Option<i64>,
    pub(in crate::ui::gallery) current_project: Option<PathBuf>,
    pub(in crate::ui::gallery) focus_handle: FocusHandle,
    pub(in crate::ui::gallery) _decode_tasks: Vec<Task<()>>,
    pub(in crate::ui::gallery) _subscriptions: Vec<Subscription>,
}
