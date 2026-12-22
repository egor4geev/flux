use crate::motion::Leaving;
use crate::ui::notifications::Shown;

/// A place in the stack: a card on screen, or one that has gone and slides out.
pub(in crate::ui::notifications) enum Slot {
    Shown(Shown),
    Leaving(Leaving<Shown>),
}
