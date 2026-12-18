use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use flux_plugin::api::ui::GallerySpec;
use gpui::{Bounds, Pixels, ScrollHandle, SharedString, Task};

use crate::plugins::ui::gallery::Viewer;

pub struct Gallery {
    pub(in crate::plugins::ui::gallery) plugin: SharedString,
    pub(in crate::plugins::ui::gallery) spec: GallerySpec,
    /// The window keeps its content's height: the gallery has [`NATURAL_HEIGHT`](crate::plugins::ui::gallery::implementations::gallery_view::NATURAL_HEIGHT).
    pub(in crate::plugins::ui::gallery) natural: bool,
    pub(in crate::plugins::ui::gallery) scroll: ScrollHandle,
    /// The gallery's area as last drawn.
    pub(in crate::plugins::ui::gallery) viewport: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The last `visible` sent, when, and the one waiting for its turn.
    pub(in crate::plugins::ui::gallery) visible_sent: Option<(String, String)>,
    pub(in crate::plugins::ui::gallery) visible_at: Option<Instant>,
    pub(in crate::plugins::ui::gallery) visible_timer: Option<Task<()>>,
    /// `load-older` went out in this state of `more`.
    pub(in crate::plugins::ui::gallery) asked_older: bool,
    /// The media viewer the gallery opened, while it is open.
    pub(in crate::plugins::ui::gallery) viewer: Option<Viewer>,
}
