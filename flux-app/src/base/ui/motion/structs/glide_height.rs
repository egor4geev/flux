use gpui::{AnyElement, ElementId};

pub struct GlideHeight {
    pub(in crate::base::ui::motion) id: ElementId,
    pub(in crate::base::ui::motion) content: Option<AnyElement>,
}
