// --- Gliding to a target ---

/// A value a [`Transition`](crate::base::ui::motion::structs::transition::Transition) can glide: numbers, pairs, quads, colors.
pub trait Animatable: Copy + PartialEq + 'static {
    fn lerp(from: Self, to: Self, t: f32) -> Self;
}
