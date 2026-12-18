use crate::base::ui::components::CheckState;

impl CheckState {
    pub fn from_bool(on: bool) -> Self {
        if on {
            CheckState::Checked
        } else {
            CheckState::Unchecked
        }
    }
}
