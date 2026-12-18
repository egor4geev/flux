use gpui::{Entity, FocusHandle};

use crate::base::ui::dialog::DialogLayer;

/// What gpui holds in its prompt slot: the layer, and the answer of one dialog.
pub(in crate::base::ui::dialog) struct Ticket {
    pub(in crate::base::ui::dialog) layer: Entity<DialogLayer>,
    /// The focus while it is in the slot (gpui focuses its ticket): the layer's, or — while the
    /// last dialog fades out — what the answer gave the focus back to.
    pub(in crate::base::ui::dialog) focus: Option<FocusHandle>,
}
