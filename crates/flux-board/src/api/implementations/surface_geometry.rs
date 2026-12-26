use crate::api::{SurfaceGeometry, SurfaceMode};

impl SurfaceGeometry {
    /// Decides how the stage should paint on this frame given whether a real native engine cutout
    /// is attached.
    pub fn surface_mode(&self, native_cutout: bool) -> SurfaceMode {
        if self.board_id.is_none() || self.rect.is_none() {
            return SurfaceMode::OpaqueBacking;
        }
        if !self.live_wanted {
            return SurfaceMode::SnapshotFallback;
        }
        if !self.page_ready {
            return SurfaceMode::OpaqueBacking;
        }
        if native_cutout {
            SurfaceMode::Live
        } else {
            SurfaceMode::SnapshotFallback
        }
    }

    /// True when two geometry reports are visually identical for native-page positioning.
    pub fn approx_eq(&self, other: &Self) -> bool {
        self.board_id == other.board_id
            && self.revision == other.revision
            && self.placement == other.placement
            && self.live_wanted == other.live_wanted
            && self.page_ready == other.page_ready
            && (self.corner_radius - other.corner_radius).abs() < 0.5
            && match (self.rect, other.rect) {
                (Some(a), Some(b)) => a.approx_eq(b),
                (None, None) => true,
                _ => false,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Placement;
    use crate::api::LogicalRect;

    #[test]
    fn opaque_backing_until_ready_and_snapshot_when_occluded() {
        let base = SurfaceGeometry {
            board_id: Some("plan".into()),
            revision: 1,
            placement: Placement::Side,
            rect: Some(LogicalRect {
                x: 600.,
                y: 80.,
                width: 620.,
                height: 700.,
            }),
            corner_radius: 12.,
            live_wanted: true,
            page_ready: false,
        };
        assert_eq!(base.surface_mode(true), SurfaceMode::OpaqueBacking);
        let ready = SurfaceGeometry {
            page_ready: true,
            ..base.clone()
        };
        assert_eq!(ready.surface_mode(true), SurfaceMode::Live);
        assert_eq!(ready.surface_mode(false), SurfaceMode::SnapshotFallback);
        let occluded = SurfaceGeometry {
            live_wanted: false,
            ..ready
        };
        assert_eq!(occluded.surface_mode(true), SurfaceMode::SnapshotFallback);
    }
}
