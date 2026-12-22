use gpui::ElementId;

use crate::model::motion::{Animatable, Curve};

pub struct Transition<E, T: Animatable> {
    pub(in crate::ui::motion) id: ElementId,
    pub(in crate::ui::motion) element: Option<E>,
    pub(in crate::ui::motion) target: T,
    pub(in crate::ui::motion) initial: Option<T>,
    pub(in crate::ui::motion) curve: Curve,
    pub(in crate::ui::motion) animator: Box<dyn Fn(E, T) -> E>,
}
