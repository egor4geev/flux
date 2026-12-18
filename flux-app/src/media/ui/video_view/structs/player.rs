use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use flux_media::video::VideoPlayer;
use gpui::{Bounds, Pixels, SharedString, Task};

use crate::media::ui::video_view::Shown;

pub struct VideoView {
    pub(in crate::media::ui::video_view) path: PathBuf,
    pub(in crate::media::ui::video_view) player: Option<VideoPlayer>,
    pub(in crate::media::ui::video_view) error: Option<SharedString>,
    pub(in crate::media::ui::video_view) frame: Option<Shown>,
    pub(in crate::media::ui::video_view) volume: f32,
    pub(in crate::media::ui::video_view) speed: f32,
    /// The seek bar as last drawn: a click's place in it.
    pub(in crate::media::ui::video_view) seek_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(in crate::media::ui::video_view) volume_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(in crate::media::ui::video_view) seeking: bool,
    pub(in crate::media::ui::video_view) ticker: Option<Task<()>>,
    pub(in crate::media::ui::video_view) _listen: Option<Task<()>>,
}
