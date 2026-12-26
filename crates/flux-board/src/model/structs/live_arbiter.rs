use crate::api::SurfaceKey;

/// Enforces that at most one chat board owns the single live system web page at a time.
#[derive(Debug, Default)]
pub struct LiveBoardArbiter {
    pub(in crate::model) active: Option<SurfaceKey>,
}
