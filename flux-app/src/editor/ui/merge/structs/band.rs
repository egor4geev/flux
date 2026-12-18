/// Where a block is in a strip: the tops and bottoms of its lines on each edge, relative to the top
/// of the text.
pub(in crate::editor::ui::merge) struct Band {
    pub(in crate::editor::ui::merge) left_top: f32,
    pub(in crate::editor::ui::merge) left_bottom: f32,
    pub(in crate::editor::ui::merge) right_top: f32,
    pub(in crate::editor::ui::merge) right_bottom: f32,
}
