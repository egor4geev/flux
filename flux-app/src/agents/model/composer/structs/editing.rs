use std::sync::Arc;

use gpui::Image;

use crate::agents::session::EditPoint;

/// A sent message back in the field (part 10.2), and what the field held before it — back on Esc.
pub(in crate::agents) struct Editing {
    pub(in crate::agents) point: EditPoint,
    pub(in crate::agents) draft: String,
    pub(in crate::agents) draft_images: Vec<Arc<Image>>,
}
