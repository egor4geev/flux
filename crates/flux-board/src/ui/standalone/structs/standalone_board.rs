use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{Bounds, FocusHandle, Pixels, Point, RenderImage, Subscription, Task};

use crate::api::BoardNetworkView;
use crate::api::gallery::BoardSnapshotLoader;
use crate::model::structs::standalone_session::StandaloneSession;
use crate::ui::standalone::enums::standalone_bar_mode::StandaloneBarMode;
use crate::ui::standalone::structs::standalone_motion::StandaloneMotion;

/// Full-screen standalone board view without chat (3.3).
pub struct StandaloneBoard {
    pub(in crate::ui::standalone) session: StandaloneSession,
    pub(in crate::ui::standalone) loader: Option<Arc<dyn BoardSnapshotLoader>>,
    pub(in crate::ui::standalone) snapshot: Option<Arc<RenderImage>>,
    pub(in crate::ui::standalone) snapshot_owned: bool,
    pub(in crate::ui::standalone) snapshot_tag: Option<(String, bool)>,
    pub(in crate::ui::standalone) bar_mode: StandaloneBarMode,
    pub(in crate::ui::standalone) ask_menu: Option<(Point<Pixels>, usize)>,
    pub(in crate::ui::standalone) quiet_bar: bool,
    pub(in crate::ui::standalone) network: BoardNetworkView,
    pub(in crate::ui::standalone) reveal_pending_url: bool,
    pub(in crate::ui::standalone) viewport_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(in crate::ui::standalone) page_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(in crate::ui::standalone) motion: StandaloneMotion,
    pub(in crate::ui::standalone) now_override: Option<i64>,
    pub(in crate::ui::standalone) focus_handle: FocusHandle,
    pub(in crate::ui::standalone) _load_task: Option<Task<()>>,
    pub(in crate::ui::standalone) _release: Subscription,
}
