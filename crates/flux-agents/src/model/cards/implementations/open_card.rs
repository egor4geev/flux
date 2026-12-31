//! Which card of a chat is open while a run waits to be allowed, and what a key may do there.

use crate::model::cards::{Choice, Sight};

/// Half a point of rounding isn't a cut.
const ROUNDING: f32 = 0.5;

/// The questions folded into a line each: with one of Flux's own about a run among them (`true`),
/// only the one with the keys is whole. Without, every card stands as it is.
pub(crate) fn folded<'a>(asked: &[(&'a str, bool)], keys: Option<&str>) -> Vec<&'a str> {
    if !asked.iter().any(|(_, runs)| *runs) {
        return Vec::new();
    }
    let others = asked.iter().filter(|(id, _)| keys != Some(*id));
    others.map(|(id, _)| *id).collect()
}

/// Whether a key may take this answer to a question about a run: it lets the run go only while
/// what has to stop and the answers are whole in sight. `None` — they haven't been drawn.
pub(crate) fn key_takes(choice: &Choice, answers: Option<Sight>) -> bool {
    !matches!(choice, Choice::Allow { .. }) || answers.is_some_and(Sight::whole)
}

impl Sight {
    fn whole(self) -> bool {
        self.top >= self.from - ROUNDING && self.bottom <= self.to + ROUNDING
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn while_a_run_waits_only_the_card_with_the_keys_is_open() {
        // The agent's own command first, then the run; and the other way round.
        for asked in [
            [("bash", false), ("run", true)],
            [("run", true), ("bash", false)],
        ] {
            assert_eq!(folded(&asked, Some("run")), ["bash"]);
            assert_eq!(folded(&asked, Some("bash")), ["run"]);
        }
        let many = [("plan", false), ("run", true), ("launch", true)];
        assert_eq!(folded(&many, Some("launch")), ["plan", "run"]);
        // The agent's own questions stand as they did.
        assert!(folded(&[("bash", false), ("plan", false)], Some("plan")).is_empty());
    }

    #[test]
    fn a_key_lets_a_run_go_only_with_the_warning_and_the_answers_in_sight() {
        let sight = |top, bottom| {
            Some(Sight {
                top,
                bottom,
                from: 90.,
                to: 500.,
            })
        };
        let once = Choice::Allow {
            remember: Vec::new(),
        };
        let kept = Choice::Allow {
            remember: vec![serde_json::json!({"type": "fluxSession"})],
        };
        for allow in [&once, &kept] {
            assert!(key_takes(allow, sight(400., 500.4)));
            // Under the lower edge, over the upper one, not drawn at all.
            assert!(!key_takes(allow, sight(440., 540.)));
            assert!(!key_takes(allow, sight(80., 180.)));
            assert!(!key_takes(allow, sight(520., 600.)));
            assert!(!key_takes(allow, None));
        }
        assert!(key_takes(&Choice::Deny, sight(440., 540.)));
        assert!(key_takes(&Choice::Deny, None));
    }
}
