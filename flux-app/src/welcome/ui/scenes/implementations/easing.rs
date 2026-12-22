/// The part of a show between `from` and `to` (both 0–1), eased out: 0 before it, 1 after it.
pub fn phase(progress: f32, from: f32, to: f32) -> f32 {
    let t = ((progress - from) / (to - from)).clamp(0., 1.);
    1. - (1. - t).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_ease_from_zero_to_one() {
        assert_eq!(phase(0., 0.2, 0.6), 0.);
        assert_eq!(phase(0.2, 0.2, 0.6), 0.);
        assert_eq!(phase(0.6, 0.2, 0.6), 1.);
        assert_eq!(phase(1., 0.2, 0.6), 1.);
        assert!(phase(0.4, 0.2, 0.6) > 0.5);
    }
}
