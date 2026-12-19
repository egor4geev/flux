use gpui::{ElementId, Pixels};

use crate::base::ui::motion::Look;

/// The element of [`Appear::apply_from`](crate::base::ui::motion::structs::appear::Appear::apply_from) and [`leaving_from`](crate::base::ui::motion::implementations::leaving_styles::leaving_from): the fade (and an appearing offset)
/// on the element's own style, the scale around the window point when it paints.
pub struct FromPoint<E> {
    pub(in crate::base::ui::motion) id: Option<ElementId>,
    pub(in crate::base::ui::motion) anchor: gpui::Point<Pixels>,
    pub(in crate::base::ui::motion) element: Option<E>,
    pub(in crate::base::ui::motion) look: Look,
}
