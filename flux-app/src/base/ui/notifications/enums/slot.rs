use crate::base::motion::Leaving;
use crate::base::ui::notifications::Shown;

/// A place in the stack: a card on screen, or one that has gone and slides out.
pub(in crate::base::ui::notifications) enum Slot {
    Shown(Shown),
    Leaving(Leaving<Shown>),
}
