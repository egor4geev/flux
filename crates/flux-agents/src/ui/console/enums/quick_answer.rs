/// A button of a permission in the console.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::console) enum QuickAnswer {
    Allow,
    Always,
    /// Not everything that would run is in sight here: it is seen, and allowed, in the chat.
    OpenChat,
    Deny,
}
