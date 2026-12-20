use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use gpui::{
    FocusHandle, Pixels, RenderImage, ScrollHandle, SharedString, Size, Subscription, Task,
};

use crate::media::model::image_view::{HandZoom, ImageSource, Pan};
use crate::media::ui::image_view::{Load, Place, Zoom, ZoomGlide};

pub struct ImageView {
    pub(in crate::media::ui::image_view) source: ImageSource,
    pub(in crate::media::ui::image_view) place: Place,
    pub(in crate::media::ui::image_view) title: SharedString,
    pub(in crate::media::ui::image_view) focus_handle: FocusHandle,
    pub(in crate::media::ui::image_view) scroll: ScrollHandle,
    pub(in crate::media::ui::image_view) load: Load,
    pub(in crate::media::ui::image_view) zoom: Zoom,
    /// The size of the area the picture is shown in, as last drawn.
    pub(in crate::media::ui::image_view) viewport: Rc<Cell<Size<Pixels>>>,
    pub(in crate::media::ui::image_view) pan: Option<Pan>,
    /// The size of the file (or the bytes), "PNG"… — for the toolbar.
    pub(in crate::media::ui::image_view) bytes: u64,
    pub(in crate::media::ui::image_view) format: &'static str,
    /// When the file was last written, as read: a change on disk reads it again.
    pub(in crate::media::ui::image_view) modified: Option<SystemTime>,
    /// The text of an SVG being edited in its tab, shown instead of the file's (live preview).
    pub(in crate::media::ui::image_view) text: Option<String>,
    /// When the picture in sight came: it fades in ([`motion::FADE`]) — on its own after
    /// "Loading…", over the picture it replaced after a reload. `None` once in place.
    ///
    /// [`motion::FADE`]: crate::base::motion::FADE
    pub(in crate::media::ui::image_view) appeared: Option<Instant>,
    /// The picture a reload replaced, fading out under the new one.
    pub(in crate::media::ui::image_view) previous: Option<Arc<RenderImage>>,
    pub(in crate::media::ui::image_view) glide: Option<ZoomGlide>,
    pub(in crate::media::ui::image_view) hand: Option<HandZoom>,
    /// The largest size a raster picture is kept at for the screen (device pixels): the largest
    /// display's, as last drawn.
    pub(in crate::media::ui::image_view) display: (u32, u32),
    /// Watches whether the view is still drawn while it holds a picture ([`Self::watch`]).
    pub(in crate::media::ui::image_view) _watch: Option<Task<()>>,
    pub(in crate::media::ui::image_view) _loading: Option<Task<()>>,
    pub(in crate::media::ui::image_view) _release: Subscription,
}
