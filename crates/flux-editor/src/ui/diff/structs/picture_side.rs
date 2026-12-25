use gpui::{Entity, Task};

use crate::model::diff::PictureVersion;
use flux_media_ui::image_view::ImageView;

/// One of the two versions of a picture.
#[derive(Default)]
pub struct PictureSide {
    /// Which one it is; `None` — not known yet.
    pub(in crate::ui::diff) version: Option<PictureVersion>,
    /// The picture; `None` — it is being read, or there is none.
    pub(in crate::ui::diff) view: Option<Entity<ImageView>>,
    /// Reads it out of the repository.
    pub(in crate::ui::diff) reading: Option<Task<()>>,
}
