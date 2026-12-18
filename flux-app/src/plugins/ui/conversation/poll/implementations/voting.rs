use std::collections::BTreeSet;

use flux_plugin::api::ui::PollOption;

use crate::plugins::ui::conversation::poll::Verdict;

/// A poll's width in its bubble (up to the bubble's own): its rows and bars read best not too
/// wide, as in the messengers.
pub(in crate::plugins::ui::conversation) const WIDTH: f32 = 300.;

pub(in crate::plugins::ui::conversation::poll) fn verdict(
    option: &PollOption,
    quiz: bool,
) -> Verdict {
    match (option.correct, option.chosen) {
        (true, _) => Verdict::Right,
        (false, true) if quiz => Verdict::Wrong,
        (false, true) => Verdict::Chosen,
        (false, false) => Verdict::Plain,
    }
}

/// The options to send for a click on `option`: a single choice votes at once; several — the
/// checked ones change, and none goes yet.
pub(in crate::plugins::ui::conversation::poll) fn click(
    multiple: bool,
    checked: &mut BTreeSet<u32>,
    option: u32,
) -> Option<Vec<u32>> {
    if !multiple {
        return Some(vec![option]);
    }
    if !checked.remove(&option) {
        checked.insert(option);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::ui::conversation::poll::Polls;

    fn option(chosen: bool, correct: bool) -> PollOption {
        PollOption {
            text: Vec::new(),
            percent: 50,
            chosen,
            correct,
        }
    }

    #[test]
    fn a_single_choice_votes_at_once_several_wait_for_vote() {
        let mut checked = BTreeSet::new();
        assert_eq!(click(false, &mut checked, 2), Some(vec![2]));
        assert!(checked.is_empty());
        assert_eq!(click(true, &mut checked, 2), None);
        assert_eq!(click(true, &mut checked, 0), None);
        assert_eq!(checked.iter().copied().collect::<Vec<_>>(), [0, 2]);
        // A second click clears it.
        assert_eq!(click(true, &mut checked, 2), None);
        assert_eq!(checked.iter().copied().collect::<Vec<_>>(), [0]);
    }

    #[test]
    fn answered_options_are_marked_as_the_poll_kind_says() {
        assert_eq!(verdict(&option(false, false), false), Verdict::Plain);
        assert_eq!(verdict(&option(true, false), false), Verdict::Chosen);
        // A quiz: the right answer, chosen or not; the user's wrong one.
        assert_eq!(verdict(&option(true, true), true), Verdict::Right);
        assert_eq!(verdict(&option(false, true), true), Verdict::Right);
        assert_eq!(verdict(&option(true, false), true), Verdict::Wrong);
        assert_eq!(verdict(&option(false, false), true), Verdict::Plain);
        let ui = crate::base::theme::Theme::flux_night().ui;
        assert_eq!(Verdict::Right.color(ui), ui.success);
        assert_eq!(Verdict::Wrong.color(ui), ui.error);
        assert_eq!(Verdict::Chosen.color(ui), ui.accent);
    }

    #[test]
    fn forgetting_a_message_drops_what_was_checked_in_it() {
        let mut polls = Polls::default();
        polls
            .checked
            .insert(("m1".into(), 0), BTreeSet::from([1u32]));
        polls
            .checked
            .insert(("m2".into(), 0), BTreeSet::from([0u32]));
        polls.forget("m1");
        assert_eq!(polls.checked.len(), 1);
        assert!(polls.checked.contains_key(&("m2".to_string(), 0)));
    }
}
