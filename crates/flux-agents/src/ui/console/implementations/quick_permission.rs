use flux_agent::Answer;
use gpui::Window;

use crate::model::cards::may_allow;
use crate::ui::blocks::text_lines;
use crate::ui::console::{QuickAnswer, QuickPermission};
use flux_base::theme;

/// So many lines of what runs, of what stops for it, and of any other fact a row shows.
pub(in crate::ui::console) const COMMAND_LINES: usize = 4;
pub(in crate::ui::console) const STOPS_LINES: usize = 3;
pub(in crate::ui::console) const FACT_LINES: usize = 2;

/// At the sides of the command in its box; the sign before what stops, with its gap.
pub(in crate::ui::console) const COMMAND_PADDING: f32 = 8.;
pub(in crate::ui::console) const STOPS_SIGN: f32 = 12.;
pub(in crate::ui::console) const STOPS_GAP: f32 = 5.;

/// The lines are counted for a row this much narrower than it is drawn: a line too many only
/// sends the user to the chat, a line too few would allow what isn't in sight.
const SPARE: f32 = 4.;

impl QuickPermission {
    /// The buttons, in the order the number keys take them.
    pub(in crate::ui::console) fn answers(&self) -> Vec<QuickAnswer> {
        if self.runs && !self.whole {
            return vec![QuickAnswer::OpenChat, QuickAnswer::Deny];
        }
        let always = self.always_label.as_ref().map(|_| QuickAnswer::Always);
        let mut answers = vec![QuickAnswer::Allow];
        answers.extend(always);
        answers.push(QuickAnswer::Deny);
        answers
    }

    /// The word for the agent; `None` — the button doesn't answer.
    pub(in crate::ui::console) fn word(&self, answer: QuickAnswer) -> Option<Answer> {
        Some(match answer {
            QuickAnswer::Allow => Answer::Allow {
                remember: Vec::new(),
            },
            QuickAnswer::Always => match self.always_option_id.clone() {
                Some(option_id) => Answer::ChooseOption { option_id },
                None => Answer::Allow {
                    remember: self.allow_suggestions.clone(),
                },
            },
            QuickAnswer::Deny => Answer::Deny {
                message: String::new(),
                interrupt: false,
            },
            QuickAnswer::OpenChat => return None,
        })
    }

    /// A fact as the row says it.
    pub(in crate::ui::console) fn fact_line(name: &str, text: &str) -> String {
        format!("{name}: {text}")
    }

    /// Looks whether all of it fits in a row that is drawn `width` wide.
    pub(in crate::ui::console) fn measure(&mut self, width: f32, window: &Window) {
        if !self.runs {
            return;
        }
        let width = width - SPARE;
        let lines = |text: &str, code: bool, width: f32| {
            let font = if code {
                theme::code_font()
            } else {
                theme::ui_font()
            };
            text_lines(text, font, theme::TEXT_SM, width, window)
        };
        let command = lines(&self.detail, true, width - 2. * COMMAND_PADDING);
        let facts = self
            .facts
            .iter()
            .map(|(name, text, most)| (lines(&Self::fact_line(name, text), false, width), *most));
        let stops = self.stops.iter().map(|stops| {
            let taken = lines(stops, false, width - STOPS_SIGN - STOPS_GAP);
            (taken, STOPS_LINES)
        });
        let parts = [(command, COMMAND_LINES)];
        self.whole = may_allow(parts.into_iter().chain(facts).chain(stops));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(whole: bool) -> QuickPermission {
        QuickPermission {
            request: "r".into(),
            detail: "node server.js".into(),
            always_label: Some("Allow in This Session".into()),
            always_option_id: None,
            always_about: None,
            runs: true,
            facts: Vec::new(),
            stops: None,
            whole,
            allow_suggestions: vec![serde_json::json!({ "type": "fluxSession" })],
        }
    }

    #[test]
    fn a_run_that_is_not_in_sight_whole_cannot_be_allowed_in_the_console() {
        use QuickAnswer::*;
        assert_eq!(run(true).answers(), [Allow, Always, Deny]);
        assert_eq!(run(false).answers(), [OpenChat, Deny]);
        assert_eq!(run(false).word(OpenChat), None);
        // The agents' own permissions are asked about as before.
        let mut other = run(false);
        other.runs = false;
        other.always_label = None;
        assert_eq!(other.answers(), [Allow, Deny]);
    }
}
