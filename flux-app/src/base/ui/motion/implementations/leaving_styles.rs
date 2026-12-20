//! The style of what leaves: fading and shrinking, from a point.

use gpui::{AnyElement, IntoElement, Pixels, Styled};

use crate::base::model::motion::{EXIT_SCALE, lerp};
use crate::base::ui::motion::{FromPoint, Look};

/// `element` as something leaving at `progress` (0 → 1): fading out and shrinking a little
/// toward `origin` (fractions of its size).
pub fn leaving_style<E: Styled>(element: E, progress: f32, origin: (f32, f32)) -> E {
    element
        .opacity(1. - progress)
        .transform_scale(lerp(1., EXIT_SCALE, progress))
        .transform_origin(origin.0, origin.1)
}

/// [`leaving_style`] shrinking toward a window point — the one it grew out of
/// ([`Appear::apply_from`](crate::base::ui::motion::structs::appear::Appear::apply_from)). Inside the `anchored` too, in [`inert`](crate::base::ui::motion::implementations::inert::inert).
pub fn leaving_from<E>(element: E, progress: f32, anchor: gpui::Point<Pixels>) -> AnyElement
where
    E: Styled + IntoElement + 'static,
{
    FromPoint {
        id: None,
        anchor,
        element: Some(element),
        look: Look::Leaving(progress),
    }
    .into_any_element()
}
