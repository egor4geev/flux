/// The picture along one axis as [`ImageView::render`] lays it out: its own length, the view's,
/// and the room on either side.
///
/// [`ImageView::render`]: gpui::Render::render
#[derive(Debug, Clone, Copy)]
pub(in crate::media) struct Span {
    pub(in crate::media) natural: f32,
    pub(in crate::media) viewport: f32,
    pub(in crate::media) padding: f32,
}
