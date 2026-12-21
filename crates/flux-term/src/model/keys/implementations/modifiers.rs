use crate::model::keys::Modifiers;

impl Modifiers {
    /// The xterm modifier parameter: 1 + shift + 2·alt + 4·control; 1 means none.
    pub(in crate::model::keys) fn xterm(self) -> u8 {
        1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.control)
    }

    pub(in crate::model::keys) fn any(self) -> bool {
        self.shift || self.alt || self.control
    }
}
