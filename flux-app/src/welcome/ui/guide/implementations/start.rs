use crate::welcome::ui::guide::{Mode, Start};

impl Start {
    /// What the window shows there.
    pub(in crate::welcome::ui::guide) fn mode(self) -> Mode {
        match self {
            Start::Slide(_) => Mode::Guide,
            Start::WhatsNew => Mode::WhatsNew,
        }
    }
}
