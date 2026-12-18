use crate::flows::model::geometry::{Pt, Rect, WireCubic};

impl WireCubic {
    /// Builds a smooth horizontal S-curve matching `zen-studio.js`.
    pub fn between(p0: Pt, p3: Pt, min_handle: f32) -> Self {
        let dx = ((p3.x - p0.x).abs() * 0.48).max(min_handle);
        Self {
            p0,
            c1: Pt::new(p0.x + dx, p0.y),
            c2: Pt::new(p3.x - dx, p3.y),
            p3,
        }
    }

    /// Evaluates the cubic Bezier at parameter `t ∈ [0, 1]`.
    pub fn point_at(self, t: f32) -> Pt {
        let u = 1.0 - t;
        let uu = u * u;
        let tt = t * t;
        let uuu = uu * u;
        let ttt = tt * t;
        Pt::new(
            uuu * self.p0.x + 3.0 * uu * t * self.c1.x + 3.0 * u * tt * self.c2.x + ttt * self.p3.x,
            uuu * self.p0.y + 3.0 * uu * t * self.c1.y + 3.0 * u * tt * self.c2.y + ttt * self.p3.y,
        )
    }

    /// Midpoint `B(0.5)` for wire labels and mid-wire actions.
    pub fn midpoint(self) -> Pt {
        self.point_at(0.5)
    }

    /// Conservative bounding box covering all control points (convex hull property of Beziers).
    pub fn control_bbox(self) -> Rect {
        Rect {
            min_x: self.p0.x.min(self.c1.x).min(self.c2.x).min(self.p3.x),
            min_y: self.p0.y.min(self.c1.y).min(self.c2.y).min(self.p3.y),
            max_x: self.p0.x.max(self.c1.x).max(self.c2.x).max(self.p3.x),
            max_y: self.p0.y.max(self.c1.y).max(self.c2.y).max(self.p3.y),
        }
    }

    /// CSS/GPUI linear gradient angle in degrees pointing from `p0` to `p3`.
    ///
    /// Matches GPUI's `shaders.metal` formula `radians = (angle - 90°) * π / 180°`, where `90°`
    /// points strictly left-to-right `(+1, 0)`.
    pub fn gradient_angle_deg(self) -> f32 {
        let dx = self.p3.x - self.p0.x;
        let dy = self.p3.y - self.p0.y;
        if dx.abs() < 1e-3 && dy.abs() < 1e-3 {
            return 90.0;
        }
        (dy.atan2(dx).to_degrees() + 90.0).rem_euclid(360.0)
    }

    /// Two-stage hit-test required by the canvas optimization budget:
    /// 1. Fast AABB rejection against the padded convex-hull bounding box.
    /// 2. Piecewise-linear distance check along 12 curve segments.
    pub fn hit_test(self, pt: Pt, threshold: f32) -> Option<f32> {
        if !self.control_bbox().padded(threshold).contains(pt) {
            return None;
        }
        let dist_sq = self.distance_sq_to_point(pt);
        if dist_sq <= threshold * threshold {
            Some(dist_sq.sqrt())
        } else {
            None
        }
    }

    /// Minimum squared Euclidean distance from `pt` to a 12-segment polyline of this Bezier.
    pub fn distance_sq_to_point(self, pt: Pt) -> f32 {
        const SAMPLES: usize = 12;
        let mut prev = self.p0;
        let mut best = f32::INFINITY;
        for i in 1..=SAMPLES {
            let t = i as f32 / SAMPLES as f32;
            let curr = self.point_at(t);
            best = best.min(point_segment_dist_sq(pt, prev, curr));
            prev = curr;
        }
        best
    }
}

fn point_segment_dist_sq(p: Pt, a: Pt, b: Pt) -> f32 {
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let apx = p.x - a.x;
    let apy = p.y - a.y;
    let len_sq = abx * abx + aby * aby;
    let t = if len_sq <= 1e-6 {
        0.0
    } else {
        ((apx * abx + apy * aby) / len_sq).clamp(0.0, 1.0)
    };
    let cx = a.x + abx * t - p.x;
    let cy = a.y + aby * t - p.y;
    cx * cx + cy * cy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_cubic_hit_test_and_gradient_angle() {
        let wire = WireCubic::between(Pt::new(100.0, 200.0), Pt::new(400.0, 200.0), 60.0);
        // Horizontal left-to-right wire maps to CSS 90 degrees.
        assert!((wire.gradient_angle_deg() - 90.0).abs() < 0.01);

        // Point directly on midpoint hits with distance ~0.
        let mid = wire.midpoint();
        let hit = wire.hit_test(mid, 10.0).expect("midpoint must hit");
        assert!(hit < 0.5);

        // Point far outside AABB rejects immediately.
        assert!(wire.hit_test(Pt::new(100.0, 500.0), 10.0).is_none());

        // Point inside AABB of an S-curve but far from the curve itself must miss in stage 2.
        let sloped = WireCubic::between(Pt::new(0.0, 0.0), Pt::new(300.0, 200.0), 60.0);
        assert!(sloped.control_bbox().contains(Pt::new(10.0, 190.0)));
        assert!(sloped.hit_test(Pt::new(10.0, 190.0), 8.0).is_none());
    }
}
