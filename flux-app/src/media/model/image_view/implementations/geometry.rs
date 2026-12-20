use gpui::{Pixels, Point, Size, point, px};

use crate::media::model::image_view::{HandZoom, Pan, Span};

/// Room around the picture inside the tab.
pub(in crate::media) const PADDING: f32 = 16.;

/// Fits the picture inside the padded viewport during layout and zoom.
pub(in crate::media) fn fit_scale(
    width: f32,
    height: f32,
    viewport: Size<Pixels>,
    padding: f32,
) -> f32 {
    let room_w = (f32::from(viewport.width) - 2. * padding).max(1.);
    let room_h = (f32::from(viewport.height) - 2. * padding).max(1.);
    (room_w / width.max(1.))
        .min(room_h / height.max(1.))
        .min(1.)
}

/// Finds the picture coordinates at the viewport center before a zoom glide.
pub(in crate::media) fn middle(
    viewport: Size<Pixels>,
    offset: Point<Pixels>,
    scale: f32,
) -> (f32, f32) {
    (
        (f32::from(viewport.width) / 2. - f32::from(offset.x)) / scale,
        (f32::from(viewport.height) / 2. - f32::from(offset.y)) / scale,
    )
}

/// Places the same picture coordinates at the center on each frame of the glide.
pub(in crate::media) fn centered_offset(
    viewport: Size<Pixels>,
    middle: (f32, f32),
    scale: f32,
) -> Point<Pixels> {
    point(
        px(f32::from(viewport.width) / 2. - middle.0 * scale).min(px(0.)),
        px(f32::from(viewport.height) / 2. - middle.1 * scale).min(px(0.)),
    )
}

/// Finds the spot and scroll offset for a wheel or pinch step without moving the view.
pub(in crate::media) fn zoom_offset(
    (across, down): (Span, Span),
    hand: &Option<HandZoom>,
    position: Point<Pixels>,
    anchor: Point<Pixels>,
    offset: Point<Pixels>,
    old: f32,
    scale: f32,
) -> ((f32, f32), Point<Pixels>) {
    // The spot the last step kept, while the pointer and the picture are where it left them.
    let near = |a: Pixels, b: Pixels| (a - b).abs() < px(0.5);
    let spot = match hand {
        Some(hand)
            if hand.position == position
                && hand.scale == old
                && near(hand.offset.x, offset.x)
                && near(hand.offset.y, offset.y) =>
        {
            hand.spot
        }
        _ => (
            across.point_at(anchor.x.into(), offset.x.into(), old),
            down.point_at(anchor.y.into(), offset.y.into(), old),
        ),
    };
    let offset = point(
        px(across.offset_for(spot.0, anchor.x.into(), scale)),
        px(down.offset_for(spot.1, anchor.y.into(), scale)),
    );
    (spot, offset)
}

/// Clamps the scroll offset during a drag to the bounds of the picture content.
pub(in crate::media) fn pan_offset(
    pan: &Pan,
    position: Point<Pixels>,
    max: Size<Pixels>,
) -> Point<Pixels> {
    let offset = pan.offset + (position - pan.start);
    point(
        offset.x.clamp(-max.width, px(0.)),
        offset.y.clamp(-max.height, px(0.)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn fit_respects_both_margins_and_never_enlarges() {
        let viewport = size(px(432.), px(232.));
        assert_eq!(fit_scale(800., 200., viewport, PADDING), 0.5);
        assert_eq!(fit_scale(200., 800., viewport, PADDING), 0.25);
        assert_eq!(fit_scale(20., 10., viewport, PADDING), 1.);
    }

    #[test]
    fn a_glide_keeps_the_middle_until_it_reaches_the_start() {
        let viewport = size(px(400.), px(200.));
        let spot = middle(viewport, point(px(-50.), px(-20.)), 1.);
        assert_eq!(spot, (250., 120.));
        let offset = centered_offset(viewport, spot, 2.);
        assert_eq!(middle(viewport, offset, 2.), spot);
        assert_eq!(centered_offset(viewport, spot, 0.5), Point::default());
    }

    #[test]
    fn a_pinch_remembers_the_spot_while_the_picture_cannot_scroll() {
        let span = Span {
            natural: 600.,
            viewport: 800.,
            padding: PADDING,
        };
        let position = point(px(240.), px(350.));
        let anchor = point(px(200.), px(300.));
        let (spot, offset) = zoom_offset(
            (span, span),
            &None,
            position,
            anchor,
            Point::default(),
            1.,
            1.25,
        );
        assert_eq!(spot, (100., 200.));
        assert_eq!(offset, Point::default());
        let hand = Some(HandZoom {
            position,
            spot,
            scale: 1.25,
            offset,
        });
        let (next, moved) = zoom_offset((span, span), &hand, position, anchor, offset, 1.25, 2.);
        assert_eq!(next, spot);
        assert_eq!(moved, point(px(-16.), px(-116.)));
    }

    #[test]
    fn dragging_stops_at_each_edge() {
        let pan = Pan {
            start: point(px(50.), px(60.)),
            offset: point(px(-10.), px(-20.)),
        };
        let max = size(px(30.), px(50.));
        assert_eq!(
            pan_offset(&pan, point(px(5.), px(90.)), max),
            point(px(-30.), px(0.))
        );
        assert_eq!(
            pan_offset(&pan, point(px(70.), px(10.)), max),
            point(px(0.), px(-50.))
        );
    }
}
