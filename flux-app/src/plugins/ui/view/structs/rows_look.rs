/// What a tree's rows share when drawn: the card's height (room for tags and buttons when some
/// row has them), and the room of a card's line of tags.
#[derive(Clone, Copy)]
pub(in crate::plugins::ui::view) struct RowsLook {
    pub(in crate::plugins::ui::view) height: f32,
    pub(in crate::plugins::ui::view) actions: bool,
    pub(in crate::plugins::ui::view) tags_width: Option<f32>,
}
