/// How often something moving in the conversation asks to be drawn again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::agents::ui::transcript) enum Redraw {
    None,
    /// At the next tick of the 30 fps grid streamed text redraws on: what moves while Claude
    /// streams adds no frames of its own.
    Tick,
    /// Every frame: what the user did (a click, a message sent) — rare and watched.
    Frame,
}
