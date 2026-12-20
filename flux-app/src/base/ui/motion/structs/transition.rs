use gpui::ElementId;

use crate::base::model::motion::{Animatable, Curve};

pub struct Transition<E, T: Animatable> {
    pub(in crate::base::ui::motion) id: ElementId,
    pub(in crate::base::ui::motion) element: Option<E>,
    pub(in crate::base::ui::motion) target: T,
    pub(in crate::base::ui::motion) initial: Option<T>,
    pub(in crate::base::ui::motion) curve: Curve,
    pub(in crate::base::ui::motion) animator: Box<dyn Fn(E, T) -> E>,
}
