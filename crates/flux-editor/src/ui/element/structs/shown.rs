use gpui::{AnyElement, Entity, EntityId};

use crate::Editor;

/// An editor as one of its views: drawn by a host (a diff) or in its own tab. While it is drawn, the
/// editor's scroll, rows and layout are this view's.
pub struct Shown {
    pub(in crate::ui::element) editor: Entity<Editor>,
    pub(in crate::ui::element) host: Option<EntityId>,
    pub(in crate::ui::element) child: AnyElement,
}
