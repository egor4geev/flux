use flux_flow::NodeId;

use crate::flows::model::geometry::{CanvasCamera, Pt, Rect};
use crate::flows::model::groups::Marquee;

impl Marquee {
    pub(in crate::flows) fn rect(&self) -> Rect {
        Rect {
            min_x: self.start.x.min(self.current.x),
            min_y: self.start.y.min(self.current.y),
            max_x: self.start.x.max(self.current.x),
            max_y: self.start.y.max(self.current.y),
        }
    }
}

/// Recompute intersecting blocks on pointer movement using the current canvas transform.
pub(in crate::flows) fn update_marquee_hits(
    marquee: &mut Marquee,
    local: Pt,
    camera: CanvasCamera,
    rects: &[(NodeId, Rect)],
) {
    marquee.current = local;
    let screen = marquee.rect();
    let world = Rect {
        min_x: camera
            .screen_to_world(Pt::new(screen.min_x, screen.min_y))
            .x,
        min_y: camera
            .screen_to_world(Pt::new(screen.min_x, screen.min_y))
            .y,
        max_x: camera
            .screen_to_world(Pt::new(screen.max_x, screen.max_y))
            .x,
        max_y: camera
            .screen_to_world(Pt::new(screen.max_x, screen.max_y))
            .y,
    };
    marquee.hits = rects
        .iter()
        .filter(|(_, r)| r.intersects(world))
        .map(|(id, _)| id.clone())
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reverse_drag_uses_camera_pan_and_zoom() {
        let mut marquee = Marquee {
            start: Pt::new(50.0, 50.0),
            current: Pt::default(),
            base: vec![],
            hits: vec![],
        };
        let camera = CanvasCamera {
            pan_x: 10.0,
            pan_y: 10.0,
            zoom: 2.0,
        };
        let rects = [
            (NodeId::from("inside"), Rect::from_xywh(6.0, 6.0, 2.0, 2.0)),
            (
                NodeId::from("outside"),
                Rect::from_xywh(25.0, 25.0, 2.0, 2.0),
            ),
        ];
        update_marquee_hits(&mut marquee, Pt::new(20.0, 20.0), camera, &rects);
        assert_eq!(marquee.hits, [NodeId::from("inside")]);
    }
}
