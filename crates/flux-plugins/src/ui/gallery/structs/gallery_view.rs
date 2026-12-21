use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use flux_plugin::api::ui::GallerySpec;
use gpui::{Bounds, Pixels, ScrollHandle, SharedString, Task};

use crate::ui::gallery::Viewer;

pub struct Gallery {
    pub(in crate::ui::gallery) plugin: SharedString,
    pub(in crate::ui::gallery) spec: GallerySpec,
    /// The window keeps its content's height: the gallery has [`NATURAL_HEIGHT`](crate::ui::gallery::implementations::gallery_view::NATURAL_HEIGHT).
    pub(in crate::ui::gallery) natural: bool,
    pub(in crate::ui::gallery) scroll: ScrollHandle,
    /// The gallery's area as last drawn.
    pub(in crate::ui::gallery) viewport: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The last `visible` sent, when, and the one waiting for its turn.
    pub(in crate::ui::gallery) visible_sent: Option<(String, String)>,
    pub(in crate::ui::gallery) visible_at: Option<Instant>,
    pub(in crate::ui::gallery) visible_timer: Option<Task<()>>,
    /// `load-older` went out in this state of `more`.
    pub(in crate::ui::gallery) asked_older: bool,
    /// The media viewer the gallery opened, while it is open.
    pub(in crate::ui::gallery) viewer: Option<Viewer>,
}
