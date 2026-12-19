use crate::base::model::keymap::Stroke;

impl Stroke {
    /// `ctrl-alt-shift-key`, gpui's notation, in this order.
    pub(in crate::base::model::keymap) fn unparse(&self) -> String {
        let mut text = String::new();
        for (on, name) in [
            (self.control, "ctrl-"),
            (self.alt, "alt-"),
            (self.shift, "shift-"),
            (self.platform, "cmd-"),
            (self.function, "fn-"),
        ] {
            if on {
                text.push_str(name);
            }
        }
        text.push_str(&self.key);
        text
    }
}
