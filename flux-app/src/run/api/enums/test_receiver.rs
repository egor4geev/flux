use gpui::EntityId;

/// The chat a failed test goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TestReceiver {
    /// The current one; without any, a new one.
    Current,
    /// The one of this session: its name stood on the button.
    Chat(EntityId),
    New,
}
