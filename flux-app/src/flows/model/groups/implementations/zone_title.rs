use crate::flows::model::zones::ZONE_TITLE_H;

/// The title strip's text size, colour dot and height at zoom `z`.
pub(in crate::flows) fn zone_title_metrics(z: f32) -> (f32, f32, f32) {
    (
        (10.0 * z).clamp(7.0, 14.0),
        (6.0 * z).clamp(4.0, 9.0),
        (ZONE_TITLE_H * z).max(16.0),
    )
}

/// The screen size a group's title takes in its strip (padding, dot, the uppercase title), so the
/// canvas can keep two groups' titles apart. The text width is estimated, not measured.
pub(in crate::flows) fn zone_title_size(title: &str, z: f32) -> (f32, f32) {
    let (font_px, dot_px, strip_h) = zone_title_metrics(z);
    let text = title.chars().count() as f32 * font_px * 0.7;
    (
        14.0 * z + dot_px + (6.0 * z).max(3.0) + text + 10.0 * z,
        strip_h,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn title_size_counts_characters_and_keeps_a_minimum_height() {
        assert_eq!(zone_title_size("я", 1.0), zone_title_size("a", 1.0));
        assert_eq!(zone_title_size("a", 0.1).1, 16.0);
    }
}
