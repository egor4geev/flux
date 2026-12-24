use std::sync::Arc;

use gpui::RenderImage;

use crate::model::landscape::PictureSpec;

/// The small landscapes of a page of Settings: the scenes and the times of day to choose, the color
/// schemes. Each is prepared once, in the background, and stays while the page keeps this.
#[derive(Default)]
pub struct LandscapeCards {
    /// `None` — being prepared.
    pub(in crate::ui::landscape) pictures: Vec<(PictureSpec, Option<Arc<RenderImage>>)>,
}
