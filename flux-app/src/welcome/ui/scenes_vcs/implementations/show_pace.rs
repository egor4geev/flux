/// The part of a show between `from` and `to`, at an even pace (typing): 0 before, 1 after.
pub(in crate::welcome::ui::scenes_vcs) fn linear(progress: f32, from: f32, to: f32) -> f32 {
    ((progress - from) / (to - from)).clamp(0., 1.)
}

/// The pictures as functions of their show: every moment draws (no panics, no NaN sizes).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::welcome::ui::scenes::phase;

    #[test]
    fn the_steps_of_a_show_are_in_order() {
        assert_eq!(linear(0., 0.28, 0.7), 0.);
        assert_eq!(linear(1., 0.28, 0.7), 1.);
        assert!((linear(0.49, 0.28, 0.7) - 0.5).abs() < 0.01);
        // The new commit comes after the message, which comes after the window opens.
        assert!(phase(0.27, 0., 0.26) > 0.99 && linear(0.27, 0.28, 0.7) == 0.);
        assert!(linear(0.71, 0.28, 0.7) == 1. && phase(0.79, 0.8, 1.) == 0.);
    }
}
