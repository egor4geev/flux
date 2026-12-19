use crate::base::motion::Leaving;
use crate::base::ui::context_menu::Shown;

/// What a slot remembers between frames: the menu it drew, and the one leaving.
#[derive(Default)]
pub(in crate::base::ui::context_menu) struct SlotState {
    pub(in crate::base::ui::context_menu) shown: Option<Shown>,
    pub(in crate::base::ui::context_menu) leaving: Option<Leaving<Shown>>,
}
