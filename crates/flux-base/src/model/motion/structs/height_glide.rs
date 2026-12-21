use std::time::Instant;

/// The height of a `GlideHeight`: gliding from `from` to `to` (the content's, once measured)
/// since `since`.
#[derive(Default)]
pub struct HeightGlide {
    pub(in crate::model::motion) from: f32,
    pub(in crate::model::motion) to: Option<f32>,
    pub(in crate::model::motion) since: Option<Instant>,
}
