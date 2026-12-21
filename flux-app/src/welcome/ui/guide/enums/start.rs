use crate::welcome::ui::guide::Slide;

/// Where the guide opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Slide(Slide),
    WhatsNew,
}
