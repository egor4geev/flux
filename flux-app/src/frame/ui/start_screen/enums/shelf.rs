/// The two lists under the card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::frame::ui::start_screen) enum Shelf {
    #[default]
    Chats,
    Projects,
}
