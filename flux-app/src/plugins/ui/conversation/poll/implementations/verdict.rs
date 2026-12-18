use gpui::Hsla;

use crate::base::theme::UiColors;
use crate::plugins::ui::conversation::poll::Verdict;

impl Verdict {
    pub(in crate::plugins::ui::conversation::poll) fn color(self, ui: UiColors) -> Hsla {
        match self {
            Verdict::Plain | Verdict::Chosen => ui.accent,
            Verdict::Right => ui.success,
            Verdict::Wrong => ui.error,
        }
    }
}
