/// The picture along one axis as [`ImageView::render`] lays it out: its own length, the view's,
/// and the room on either side.
///
/// [`ImageView::render`]: gpui::Render::render
#[derive(Debug, Clone, Copy)]
pub(in crate::media::ui::image_view) struct Span {
    pub(in crate::media::ui::image_view) natural: f32,
    pub(in crate::media::ui::image_view) viewport: f32,
    pub(in crate::media::ui::image_view) padding: f32,
}
