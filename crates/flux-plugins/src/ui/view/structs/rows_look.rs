/// What a tree's rows share when drawn: the card's height (room for tags and buttons when some
/// row has them), and the room of a card's line of tags.
#[derive(Clone, Copy)]
pub(in crate::ui::view) struct RowsLook {
    pub(in crate::ui::view) height: f32,
    pub(in crate::ui::view) actions: bool,
    pub(in crate::ui::view) tags_width: Option<f32>,
}
