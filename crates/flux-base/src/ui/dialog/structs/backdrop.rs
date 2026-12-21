use std::time::Instant;

/// The backdrop's opacity gliding to `to` ([`motion::FADE`](crate::motion::FADE)), in the layer's own time: the layer
/// outlives the tickets that draw it, so the backdrop stays while one dialog gives way to the next.
pub(in crate::ui::dialog) struct Backdrop {
    pub(in crate::ui::dialog) from: f32,
    pub(in crate::ui::dialog) to: f32,
    pub(in crate::ui::dialog) since: Instant,
}
