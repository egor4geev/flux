use gpui::SharedString;

/// The way of a task from the card to a chat. It goes once: while it is on its way, sending again
/// does nothing; if it didn't get there, its text is still in the card, with the reason under it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::frame::ui::start_screen) enum Sending {
    #[default]
    Ready,
    Going,
    Failed(SharedString),
}
