use crate::Placement;
use crate::api::LogicalRect;

/// Exact geometry and readiness snapshot reported to the host whenever the stage changes.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceGeometry {
    pub board_id: Option<String>,
    pub revision: u64,
    pub placement: Placement,
    /// Stage rectangle in window logical pixels (`None` when hidden, empty, or not yet laid out).
    pub rect: Option<LogicalRect>,
    /// Stage corner radius in logical pixels (for macOS layer masking).
    pub corner_radius: f32,
    /// True only when placement is open (`Side | Top | Full`), a board is active, and no local or
    /// workspace overlay occludes the stage.
    pub live_wanted: bool,
    /// True once the host marked this `(board_id, revision)` ready (`Event::Ready`).
    pub page_ready: bool,
}
