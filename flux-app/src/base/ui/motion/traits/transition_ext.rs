use gpui::{ElementId, IntoElement};

use crate::base::model::motion::{Animatable, Curve};
use crate::base::ui::motion::Transition;

/// Glides a value to its target whenever the target changes — an implicit animation. The first
/// frame shows the target (or glides from [`TransitionExt::with_transition_from`]'s start);
/// a new target mid-way glides on from where the value is. Off: the value is the target.
pub trait TransitionExt: IntoElement + Sized + 'static {
    /// `animator` builds the element at the current value; `id` keeps the value between frames
    /// (unique among its siblings — a stateful parent's id scopes it).
    fn with_transition<T: Animatable>(
        self,
        id: impl Into<ElementId>,
        target: T,
        curve: Curve,
        animator: impl Fn(Self, T) -> Self + 'static,
    ) -> Transition<Self, T> {
        Transition {
            id: id.into(),
            element: Some(self),
            target,
            initial: None,
            curve,
            animator: Box::new(animator),
        }
    }

    /// [`TransitionExt::with_transition`] that glides from `initial` the first time it is drawn.
    fn with_transition_from<T: Animatable>(
        self,
        id: impl Into<ElementId>,
        initial: T,
        target: T,
        curve: Curve,
        animator: impl Fn(Self, T) -> Self + 'static,
    ) -> Transition<Self, T> {
        Transition {
            id: id.into(),
            element: Some(self),
            target,
            initial: Some(initial),
            curve,
            animator: Box::new(animator),
        }
    }
}
