use gpui::Hsla;

use crate::base::theme::UiColors;
use crate::ui::conversation::poll::Verdict;

impl Verdict {
    pub(in crate::ui::conversation::poll) fn color(self, ui: UiColors) -> Hsla {
        match self {
            Verdict::Plain | Verdict::Chosen => ui.accent,
            Verdict::Right => ui.success,
            Verdict::Wrong => ui.error,
        }
    }
}
