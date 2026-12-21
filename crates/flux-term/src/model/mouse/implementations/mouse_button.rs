use crate::model::mouse::MouseButton;

impl MouseButton {
    pub(in crate::model::mouse) fn is_wheel(self) -> bool {
        matches!(self, MouseButton::WheelUp | MouseButton::WheelDown)
    }
}
