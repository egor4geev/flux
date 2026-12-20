use std::time::Instant;

/// The height of a `GlideHeight`: gliding from `from` to `to` (the content's, once measured)
/// since `since`.
#[derive(Default)]
pub(in crate::base) struct HeightGlide {
    pub(in crate::base::model::motion) from: f32,
    pub(in crate::base::model::motion) to: Option<f32>,
    pub(in crate::base::model::motion) since: Option<Instant>,
}
