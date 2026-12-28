use std::sync::Arc;

use gpui::{Image, SharedString};

use crate::model::composer::EditorContext;
use crate::session::Attachment;

/// What the chips above the field show: the editor's file, a plugin's attachments, the pictures,
/// a note — the field's own, or those that went with a sent message as they leave.
#[derive(Default)]
pub(in crate::ui::composer) struct Chips {
    pub(in crate::ui::composer) context: Option<EditorContext>,
    pub(in crate::ui::composer) attachments: Vec<Attachment>,
    pub(in crate::ui::composer) images: Vec<Arc<Image>>,
    pub(in crate::ui::composer) board_annotations: Vec<flux_board::BoardAnnotation>,
    pub(in crate::ui::composer) notice: Option<SharedString>,
}
