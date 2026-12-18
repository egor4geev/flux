/// Where a block is in the strip between the sides: the tops and bottoms of its lines on each side,
/// relative to the top of the text.
pub(in crate::editor::ui::diff) struct BandGeometry {
    pub(in crate::editor::ui::diff) left_top: f32,
    pub(in crate::editor::ui::diff) left_bottom: f32,
    pub(in crate::editor::ui::diff) right_top: f32,
    pub(in crate::editor::ui::diff) right_bottom: f32,
}
