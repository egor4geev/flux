use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AnyElement, Pixels};

use crate::ui::gallery::structs::gallery_motion::GalleryMotion;

/// Paint transform based on the actual, post-flexbox bounds. Hit testing stays at the destination.
pub(in crate::ui::gallery) struct MovingCard {
    pub(in crate::ui::gallery) element: Option<AnyElement>,
    pub(in crate::ui::gallery) motion: Rc<RefCell<GalleryMotion>>,
    pub(in crate::ui::gallery) index: usize,
    /// The wall card includes its caption. List thumbnails use their whole height.
    pub(in crate::ui::gallery) thumb_height: Option<Pixels>,
    pub(in crate::ui::gallery) viewer: bool,
}
