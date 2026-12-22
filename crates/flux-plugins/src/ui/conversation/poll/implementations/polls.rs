use crate::ui::conversation::poll::Polls;

impl Polls {
    /// The message is gone or came again answered: what was checked in it goes.
    pub(in crate::ui::conversation) fn forget(&mut self, message: &str) {
        self.checked.retain(|(owner, _), _| owner != message);
    }
}
