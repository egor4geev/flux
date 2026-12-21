use gpui::{App, Entity, Window};

use crate::media::api::MediaItem;
use crate::media::image_view::ImageSource;
use crate::media::ui::image_popup::ImagePopup;

/// Opens a picture-only popup over the active window.
pub type ShowPicturesFn = fn(Vec<ImageSource>, usize, &mut Window, &mut App);

/// Opens a mixed picture/video popup over the active window and returns its handle.
pub type ShowMediaFn =
    fn(Vec<MediaItem>, usize, &mut Window, &mut App) -> Option<Entity<ImagePopup>>;

/// Dismisses the viewer popup and opens the picture in an editor tab.
pub type OpenInTabFn = fn(ImageSource, &mut Window, &mut App);

/// Window hooks supplied by the app shell so the media viewer can open over a window or promote
/// a picture into an image tab without knowing `Workspace`.
pub struct ViewerHost {
    pub(in crate::media::ui::image_popup) show_pictures: ShowPicturesFn,
    pub(in crate::media::ui::image_popup) show_media: ShowMediaFn,
    pub(in crate::media::ui::image_popup) open_in_tab: OpenInTabFn,
}
