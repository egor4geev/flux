use std::sync::Arc;

use gpui::Image;

use crate::agents::session::Attachment;

/// A message the country check sent back, as the field shows it again: the text as written (with
/// the mention of the editor's file), the pictures and the plugin's attachments as chips.
pub struct Returned {
    pub(in crate::agents::ui::composer) text: String,
    pub(in crate::agents::ui::composer) images: Vec<Arc<Image>>,
    pub(in crate::agents::ui::composer) attachments: Vec<Attachment>,
}
