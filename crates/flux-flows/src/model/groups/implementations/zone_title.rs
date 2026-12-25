/// The text size and the height of a group's title strip at this zoom.
pub(crate) fn zone_title_metrics(zoom: f32) -> (f32, f32) {
    ((12.0 * zoom).clamp(8.0, 15.0), (34.0 * zoom).max(16.0))
}

/// The room a group's title takes on the screen, so that the canvas keeps two titles apart. The
/// text's width is estimated, not measured.
pub(crate) fn zone_title_size(title: &str, zoom: f32) -> (f32, f32) {
    let (font, height) = zone_title_metrics(zoom);
    let text = title.chars().count() as f32 * font * 0.6;
    (28.0 * zoom + text, height)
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
