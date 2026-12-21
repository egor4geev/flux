use crate::motion::Leaving;
use crate::ui::context_menu::Shown;

/// What a slot remembers between frames: the menu it drew, and the one leaving.
#[derive(Default)]
pub(in crate::ui::context_menu) struct SlotState {
    pub(in crate::ui::context_menu) shown: Option<Shown>,
    pub(in crate::ui::context_menu) leaving: Option<Leaving<Shown>>,
}
