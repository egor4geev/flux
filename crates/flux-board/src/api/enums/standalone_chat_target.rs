/// Destination chat when refreshing a standalone board or asking an agent about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StandaloneChatTarget {
    /// Original chat where the board was created.
    BoardChat,
    /// Currently active workspace chat.
    CurrentChat,
    /// A brand-new chat started for this board.
    NewChat,
}
