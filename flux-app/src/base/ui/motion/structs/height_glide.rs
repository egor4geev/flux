use std::time::Instant;

/// The height of a [`GlideHeight`](crate::base::ui::motion::structs::glide_height::GlideHeight): gliding from `from` to `to` (the content's, once measured)
/// since `since`.
#[derive(Default)]
pub(in crate::base::ui::motion) struct HeightGlide {
    pub(in crate::base::ui::motion) from: f32,
    pub(in crate::base::ui::motion) to: Option<f32>,
    pub(in crate::base::ui::motion) since: Option<Instant>,
}
