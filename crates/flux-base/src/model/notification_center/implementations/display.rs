use crate::i18n::tr;
use crate::model::notification_center::Display;

impl Display {
    pub const ALL: [Display; 4] = [
        Display::Balloon,
        Display::StickyBalloon,
        Display::LogOnly,
        Display::Hidden,
    ];

    /// The value in `settings.json`.
    pub fn key(self) -> &'static str {
        match self {
            Display::Balloon => "balloon",
            Display::StickyBalloon => "sticky",
            Display::LogOnly => "log",
            Display::Hidden => "hidden",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|display| display.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Display::Balloon => tr("Balloon"),
            Display::StickyBalloon => tr("Sticky balloon"),
            Display::LogOnly => tr("Log only"),
            Display::Hidden => tr("Don't show"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::notification_center::card_life;
    use crate::notifications::{CardLife, LONG, Notification, Progress, SHORT};

    #[test]
    fn display_keys_round_trip() {
        for display in Display::ALL {
            assert_eq!(Display::from_key(display.key()), Some(display));
        }
        assert_eq!(Display::from_key("loud"), None);
    }

    #[test]
    fn cards_follow_the_display_and_do_not_disturb() {
        let info = Notification::info("Pushed");
        let with_action = Notification::info("Pushed").action("Undo", gpui::NoAction);
        let error = Notification::error("Push failed");
        assert_eq!(
            card_life(&info, Display::Balloon, false),
            Some(CardLife::Timed(SHORT))
        );
        assert_eq!(
            card_life(&with_action, Display::Balloon, false),
            Some(CardLife::Timed(LONG))
        );
        assert_eq!(
            card_life(&error, Display::Balloon, false),
            Some(CardLife::Sticky)
        );
        assert_eq!(
            card_life(&error.clone().transient(), Display::Balloon, false),
            Some(CardLife::Timed(SHORT))
        );
        assert_eq!(
            card_life(&info, Display::StickyBalloon, false),
            Some(CardLife::Sticky)
        );
        assert_eq!(card_life(&error, Display::LogOnly, false), None);
        assert_eq!(card_life(&error, Display::Hidden, false), None);
        assert_eq!(card_life(&error, Display::StickyBalloon, true), None);
        // The window says it itself.
        let quiet = error.clone().quiet();
        assert_eq!(card_life(&quiet, Display::Balloon, false), None);
    }

    #[test]
    fn a_running_task_keeps_its_card() {
        let task = Notification::info("Installing pyright").progress(Progress::Fraction(0.3));
        assert_eq!(
            card_life(&task, Display::Balloon, false),
            Some(CardLife::Sticky)
        );
        let task = task.transient().progress(Progress::Indeterminate);
        assert_eq!(
            card_life(&task, Display::Balloon, false),
            Some(CardLife::Sticky)
        );
    }
}
