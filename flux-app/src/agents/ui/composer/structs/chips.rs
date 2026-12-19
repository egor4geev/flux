use std::sync::Arc;

use gpui::{Image, SharedString};

use crate::agents::model::composer::EditorContext;
use crate::agents::session::Attachment;

/// What the chips above the field show: the editor's file, a plugin's attachments, the pictures,
/// a note — the field's own, or those that went with a sent message as they leave.
#[derive(Default)]
pub(in crate::agents::ui::composer) struct Chips {
    pub(in crate::agents::ui::composer) context: Option<EditorContext>,
    pub(in crate::agents::ui::composer) attachments: Vec<Attachment>,
    pub(in crate::agents::ui::composer) images: Vec<Arc<Image>>,
    pub(in crate::agents::ui::composer) notice: Option<SharedString>,
}
