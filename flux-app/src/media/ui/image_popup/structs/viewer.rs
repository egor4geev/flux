use gpui::{Entity, FocusHandle, Subscription};

use crate::media::api::VideoItem;
use crate::media::image_view::{ImageSource, ImageView};
use crate::media::video_view::VideoView;

pub struct ImagePopup {
    pub(in crate::media::ui::image_popup) focus_handle: FocusHandle,
    pub(in crate::media::ui::image_popup) pictures: Vec<ImageSource>,
    /// The pictures' views, made as they (or their neighbors) come into sight: each keeps its zoom.
    pub(in crate::media::ui::image_popup) views: Vec<Option<Entity<ImageView>>>,
    /// The pictures whose full size is on the way (a plugin's conversation downloads it): a
    /// spinner over them until it comes ([`Self::replace_picture`]).
    pub(in crate::media::ui::image_popup) loading: Vec<bool>,
    /// The videos among the items (the media viewer): a video's picture is its poster.
    pub(in crate::media::ui::image_popup) videos: Vec<Option<VideoItem>>,
    /// The player of the video in sight (only its).
    pub(in crate::media::ui::image_popup) player: Option<(usize, Entity<VideoView>)>,
    pub(in crate::media::ui::image_popup) index: usize,
    pub(in crate::media::ui::image_popup) _subscriptions: Vec<Subscription>,
}
