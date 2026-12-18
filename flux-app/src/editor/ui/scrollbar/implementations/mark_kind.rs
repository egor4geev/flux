use flux_git::HunkKind;
use gpui::Hsla;

use crate::base::theme::UiColors;
use crate::editor::diagnostics::Severity;
use crate::editor::ui::scrollbar::{Column, MarkKind};

impl MarkKind {
    pub(in crate::editor::ui::scrollbar) fn column(self) -> Column {
        match self {
            MarkKind::Problem(_) => Column::Problems,
            MarkKind::Match { .. } => Column::Matches,
            MarkKind::Change(_) | MarkKind::Block(_) => Column::Changes,
        }
    }

    /// The color of the mark; `None` — not drawn.
    pub(in crate::editor::ui::scrollbar) fn color(self, ui: &UiColors) -> Option<Hsla> {
        Some(match self {
            MarkKind::Problem(Severity::Info) => UiColors::tint(ui.info, 0.8),
            MarkKind::Problem(severity) => severity.color(ui)?,
            MarkKind::Match { active: false } => UiColors::tint(ui.search_match_active, 0.75),
            MarkKind::Match { active: true } => UiColors::tint(ui.search_match_active, 1.),
            MarkKind::Change(HunkKind::Added) => ui.diff_added,
            MarkKind::Change(HunkKind::Modified) => ui.diff_modified,
            MarkKind::Change(HunkKind::Deleted) => ui.diff_deleted,
            // Blocks come as backgrounds: the mark is their color made solid.
            MarkKind::Block(color) => UiColors::tint(color, 0.9),
        })
    }

    /// Of marks over one another, the higher layer is drawn on top (errors over warnings, the
    /// current find result over the others).
    pub(in crate::editor::ui::scrollbar) fn layer(self) -> u8 {
        match self {
            MarkKind::Problem(Severity::Error) => 3,
            MarkKind::Problem(Severity::Warning) | MarkKind::Match { active: true } => 2,
            MarkKind::Problem(_) => 1,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::theme::Theme;

    #[test]
    fn hints_are_not_drawn() {
        let ui = Theme::flux_night().ui;
        assert_eq!(MarkKind::Problem(Severity::Hint).color(&ui), None);
        assert!(MarkKind::Problem(Severity::Info).color(&ui).is_some());
    }
}
