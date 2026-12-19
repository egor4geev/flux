/// A picture of `width` × `height` within `max_width` × `max_height`, never larger than itself;
/// an unknown size takes a box of 4:3.
pub(in crate::plugins) fn fit(
    width: u32,
    height: u32,
    max_width: f32,
    max_height: f32,
) -> (f32, f32) {
    if width == 0 || height == 0 {
        let width = max_width.min(240.);
        return (width, (width * 0.75).min(max_height));
    }
    let (width, height) = (width as f32, height as f32);
    let scale = (max_width / width).min(max_height / height).min(1.);
    (
        (width * scale).round().max(1.),
        (height * scale).round().max(1.),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_fit_their_box_and_never_grow() {
        assert_eq!(fit(1000, 500, 360., 360.), (360., 180.));
        assert_eq!(fit(100, 50, 360., 360.), (100., 50.));
        assert_eq!(fit(500, 1000, 360., 360.), (180., 360.));
        assert_eq!(fit(0, 0, 360., 360.), (240., 180.));
    }
}
