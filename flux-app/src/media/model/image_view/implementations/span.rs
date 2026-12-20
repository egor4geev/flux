use crate::media::model::image_view::Span;

impl Span {
    /// The scrolled content's length at `scale`, and where the picture starts in it: in the middle
    /// while the picture is smaller than the view less the room, else after the room.
    fn content(self, scale: f32) -> (f32, f32) {
        let shown = self.natural * scale;
        let content = shown.max(self.viewport - 2. * self.padding) + 2. * self.padding;
        (content, (content - shown) / 2.)
    }

    /// The point of the picture (in its own pixels) at `anchor` from the view's start, the
    /// content scrolled by `offset` (0 or less) and the picture shown at `scale`.
    pub(in crate::media::model::image_view) fn point_at(
        self,
        anchor: f32,
        offset: f32,
        scale: f32,
    ) -> f32 {
        (anchor - offset - self.content(scale).1) / scale
    }

    /// The scroll offset that brings `spot` of the picture (in its own pixels) to `anchor` with the
    /// picture at `scale`, as far as the content lets it: a picture smaller than the view stays in
    /// its middle.
    pub(in crate::media::model::image_view) fn offset_for(
        self,
        spot: f32,
        anchor: f32,
        scale: f32,
    ) -> f32 {
        let (content, start) = self.content(scale);
        (anchor - start - spot * scale).clamp((self.viewport - content).min(0.), 0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::model::image_view::{PADDING, pinch_zoom};

    #[test]
    fn the_point_under_the_fingers_stays_there() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let span = Span {
            natural: 1000.,
            viewport: 800.,
            padding: PADDING,
        };
        // A picture larger than the view, scrolled; the pinch a third of the way in.
        let (anchor, offset) = (300., -100.);
        let spot = span.point_at(anchor, offset, 1.);
        for scale in [0.9, 1.1, 2., 5.] {
            let moved = span.offset_for(spot, anchor, scale);
            assert!(close(span.point_at(anchor, moved, scale), spot), "{scale}");
        }
        // A picture in the middle of the view, with room beside it: the first steps of a pinch
        // can't move it (it doesn't scroll past its start); as it grows, the spot the pinch began
        // on comes back under the fingers.
        let small = Span {
            natural: 700.,
            ..span
        };
        let spot = small.point_at(200., 0., 1.);
        assert!(close(spot, 150.));
        let (mut scale, mut offset) = (1., 0.);
        for step in 0..8 {
            scale = pinch_zoom(scale, 0.05);
            offset = small.offset_for(spot, 200., scale);
            if step == 0 {
                assert_eq!(offset, 0.);
            }
        }
        assert!(offset < 0.);
        assert!(close(small.point_at(200., offset, scale), spot));
    }

    #[test]
    fn a_zoomed_picture_stays_within_its_content() {
        let span = Span {
            natural: 1000.,
            viewport: 800.,
            padding: PADDING,
        };
        let zoomed = |anchor: f32, offset: f32, scale: f32| {
            span.offset_for(span.point_at(anchor, offset, 1.), anchor, scale)
        };
        // Zooming out at the left with the picture scrolled to its end: its end stays at the
        // view's end, not past it.
        let end = |scale: f32| 800. - span.content(scale).0;
        assert_eq!(zoomed(10., end(1.), 0.9), end(0.9));
        // At the right with the picture scrolled to its start: its start stays at the view's.
        assert_eq!(zoomed(700., 0., 0.9), 0.);
        // A picture smaller than the view isn't scrolled: it stays in the middle.
        assert_eq!(span.content(0.5), (800., 150.));
        assert_eq!(zoomed(700., -200., 0.5), 0.);
    }
}
