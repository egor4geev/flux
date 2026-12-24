/// How fast an answer types itself out (`agents.typing_speed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TypingSpeed {
    Half,
    #[default]
    Normal,
    Faster,
    Double,
}
