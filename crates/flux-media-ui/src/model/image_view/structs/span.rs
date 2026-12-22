/// The picture along one axis as [`ImageView::render`] lays it out: its own length, the view's,
/// and the room on either side.
///
/// [`ImageView::render`]: gpui::Render::render
#[derive(Debug, Clone, Copy)]
pub struct Span {
    pub natural: f32,
    pub viewport: f32,
    pub padding: f32,
}
