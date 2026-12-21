use std::sync::Arc;

use gpui::Image;

use crate::session::EditPoint;

/// A sent message back in the field (part 10.2), and what the field held before it — back on Esc.
pub(crate) struct Editing {
    pub(crate) point: EditPoint,
    pub(crate) draft: String,
    pub(crate) draft_images: Vec<Arc<Image>>,
}
