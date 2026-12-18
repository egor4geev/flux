use std::time::Instant;

/// The backdrop's opacity gliding to `to` ([`motion::FADE`](crate::base::motion::FADE)), in the layer's own time: the layer
/// outlives the tickets that draw it, so the backdrop stays while one dialog gives way to the next.
pub(in crate::base::ui::dialog) struct Backdrop {
    pub(in crate::base::ui::dialog) from: f32,
    pub(in crate::base::ui::dialog) to: f32,
    pub(in crate::base::ui::dialog) since: Instant,
}
