use gpui::Global;

use crate::media::ui::image_popup::structs::viewer_host::{
    OpenInTabFn, ShowMediaFn, ShowPicturesFn, ViewerHost,
};

impl Global for ViewerHost {}

impl ViewerHost {
    pub fn new(
        show_pictures: ShowPicturesFn,
        show_media: ShowMediaFn,
        open_in_tab: OpenInTabFn,
    ) -> Self {
        Self {
            show_pictures,
            show_media,
            open_in_tab,
        }
    }
}
