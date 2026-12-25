use gpui::SharedString;

use crate::frame::ui::start_screen::Sending;

impl Sending {
    /// The task leaves the card; `false` — it is on its way already.
    pub fn start(&mut self) -> bool {
        if *self == Sending::Going {
            return false;
        }
        *self = Sending::Going;
        true
    }

    /// The task's text changed: the reason of the last failure is about another text.
    pub fn edited(&mut self) {
        if matches!(self, Sending::Failed(_)) {
            *self = Sending::Ready;
        }
    }

    pub fn failure(&self) -> Option<&SharedString> {
        match self {
            Sending::Failed(reason) => Some(reason),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_is_sent_exactly_once() {
        let mut sending = Sending::default();
        let sent = (0..5).filter(|_| sending.start()).count();
        assert_eq!(sent, 1);
        // Typing meanwhile doesn't let a second one go.
        sending.edited();
        assert!(!sending.start());
    }

    #[test]
    fn a_failed_task_can_be_sent_again() {
        let mut sending = Sending::Failed("no way".into());
        assert_eq!(sending.failure().unwrap().as_ref(), "no way");
        sending.edited();
        assert_eq!(sending, Sending::Ready);
        let mut sending = Sending::Failed("no way".into());
        assert!(sending.start());
        assert_eq!(sending.failure(), None);
    }
}
