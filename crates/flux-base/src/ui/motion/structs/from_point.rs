use gpui::{ElementId, Pixels};

use crate::ui::motion::Look;

/// The element of [`Appear::apply_from`](crate::ui::motion::structs::appear::Appear::apply_from) and [`leaving_from`](crate::ui::motion::implementations::leaving_styles::leaving_from): the fade (and an appearing offset)
/// on the element's own style, the scale around the window point when it paints.
pub struct FromPoint<E> {
    pub(in crate::ui::motion) id: Option<ElementId>,
    pub(in crate::ui::motion) anchor: gpui::Point<Pixels>,
    pub(in crate::ui::motion) element: Option<E>,
    pub(in crate::ui::motion) look: Look,
}
