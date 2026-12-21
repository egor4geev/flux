use gpui::{AnyElement, ElementId};

pub struct GlideHeight {
    pub(in crate::ui::motion) id: ElementId,
    pub(in crate::ui::motion) content: Option<AnyElement>,
}
