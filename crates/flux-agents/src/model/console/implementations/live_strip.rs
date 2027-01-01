use crate::api::{LiveRun, LiveRunAction, LiveRunId, LiveRunState};
use crate::model::console::{LiveFit, LiveLook, LiveStrip};
use flux_base::i18n::{tr, trf, trn};

/// So many strips are in sight; the others go under "N more".
pub(crate) const SHOWN_STRIPS: usize = 2;

impl LiveStrip {
    pub(crate) fn of(run: &LiveRun) -> Self {
        let debugged = matches!(run.id, LiveRunId::Debug(_));
        let title = one_line(&run.title);
        let strip = |look, words: String| Self {
            id: run.id,
            look,
            title: title.clone(),
            short: words.clone(),
            words,
            tail: String::new(),
            failed: None,
            share: None,
            going: false,
            actions: actions(look),
        };
        match &run.state {
            LiveRunState::Preparing if debugged => Self {
                going: true,
                ..strip(LiveLook::Debugging, tr("Debugging · building…").into())
            },
            LiveRunState::Preparing => Self {
                going: true,
                ..strip(LiveLook::Program, trf("Building… · {0}", &[&title]))
            },
            LiveRunState::Running => strip(LiveLook::Program, trf("Running · {0}", &[&title])),
            LiveRunState::Testing { done, of, failed } => Self {
                failed: (*failed > 0).then(|| trn(*failed, "{n} failed", "{n} failed")),
                share: of
                    .filter(|of| *of > 0)
                    .map(|of| (*done as f32 / of as f32).clamp(0., 1.)),
                going: true,
                ..strip(LiveLook::Tests, tests_words(*done, *of))
            },
            LiveRunState::Debugging { taken: true, .. } => Self {
                short: tr("You have control").into(),
                ..strip(
                    LiveLook::Taken,
                    tr("You have control · the agent waits").into(),
                )
            },
            LiveRunState::Debugging { place: None, .. } => {
                strip(LiveLook::Debugging, tr("Debugging · running").into())
            }
            LiveRunState::Debugging {
                place: Some(place), ..
            } => {
                let place = one_line(place);
                let (file, line) = place
                    .rfind(':')
                    .map_or((&*place, ""), |at| place.split_at(at));
                Self {
                    short: trf("Paused · {0}", &[&file]),
                    tail: line.to_string(),
                    ..strip(
                        LiveLook::Debugging,
                        trf("Debugging · paused at {0}", &[&file]),
                    )
                }
            }
        }
    }

    /// What it says, whole.
    pub(crate) fn text(&self) -> String {
        format!("{}{}", self.words, self.tail)
    }
}

/// The tests' count: the runner may not say how many there are, nor that any has ended.
fn tests_words(done: usize, of: Option<usize>) -> String {
    match of {
        // More have ended than were promised: the promise is worth nothing.
        Some(of) if of > 0 && done <= of => trf("Tests · {0} of {1}", &[&done, &of]),
        _ if done == 0 => tr("Tests · running").into(),
        _ => trf("Tests · {0} done", &[&done]),
    }
}

fn actions(look: LiveLook) -> Vec<LiveRunAction> {
    match look {
        LiveLook::Program | LiveLook::Tests => vec![LiveRunAction::Open, LiveRunAction::Stop],
        LiveLook::Debugging => vec![
            LiveRunAction::Open,
            LiveRunAction::TakeOver,
            LiveRunAction::Stop,
        ],
        LiveLook::Taken => vec![
            LiveRunAction::Open,
            LiveRunAction::GiveBack,
            LiveRunAction::Stop,
        ],
    }
}

/// A name with a line break is one line of a strip; what isn't seen in it is shown.
fn one_line(text: &str) -> String {
    crate::model::cards::visible_line(text)
}

/// The button of a strip that keeps its word the longest.
pub(crate) fn main_action(actions: &[LiveRunAction]) -> Option<LiveRunAction> {
    actions
        .iter()
        .find(|action| matches!(action, LiveRunAction::TakeOver | LiveRunAction::GiveBack))
        .or(actions.first())
        .copied()
}

impl LiveFit {
    /// The most of buttons with words `words` wide, the main one's `main`, that `room` has place for.
    /// `around` is what a button takes besides its words, `sign` a sign and its gap, `bare` a button
    /// of a sign alone, `gap` what is between the buttons.
    pub(crate) fn of(
        words: &[f32],
        main: f32,
        (around, sign, bare, gap): (f32, f32, f32, f32),
        room: f32,
    ) -> Self {
        let count = words.len() as f32;
        let gaps = gap * (count - 1.).max(0.);
        let all = words.iter().sum::<f32>() + around * count + gaps;
        if all + sign * count <= room {
            LiveFit::Full
        } else if all <= room {
            LiveFit::Words
        } else if main + around + sign + bare * (count - 1.) + gaps <= room {
            LiveFit::Main
        } else {
            LiveFit::Signs
        }
    }
}

/// The debugging first, then the runs as they came: the program that stands waits for somebody.
pub(crate) fn by_need<T>(runs: &mut [T], id: impl Fn(&T) -> LiveRunId) {
    runs.sort_by_key(|run| matches!(id(run), LiveRunId::Run(_)));
}

/// The strips to draw, those in sight before and those there now: one that is gone leaves from where
/// it was.
pub(crate) fn with_leaving(before: &[LiveRunId], now: &[LiveRunId]) -> Vec<LiveRunId> {
    let mut all = now.to_vec();
    for (index, gone) in before.iter().enumerate() {
        if now.contains(gone) {
            continue;
        }
        let after = index
            .checked_sub(1)
            .and_then(|index| all.iter().position(|id| *id == before[index]));
        all.insert(after.map_or(0, |after| after + 1), *gone);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: LiveRunId, state: LiveRunState) -> LiveStrip {
        LiveStrip::of(&LiveRun {
            id,
            title: "server".into(),
            state,
        })
    }

    fn testing(done: usize, of: Option<usize>, failed: usize) -> LiveStrip {
        run(
            LiveRunId::Run(1),
            LiveRunState::Testing { done, of, failed },
        )
    }

    fn debugging(place: Option<&str>, taken: bool) -> LiveStrip {
        let place = place.map(str::to_string);
        run(
            LiveRunId::Debug(1),
            LiveRunState::Debugging { place, taken },
        )
    }

    #[test]
    fn a_program_says_its_name() {
        let going = run(LiveRunId::Run(1), LiveRunState::Running);
        assert_eq!(going.text(), "Running · server");
        assert!(!going.going, "a server runs for hours without a frame");
        let built = run(LiveRunId::Run(1), LiveRunState::Preparing);
        assert_eq!(built.text(), "Building… · server");
        assert!(built.going);
    }

    #[test]
    fn tests_count_what_is_known() {
        let known = testing(9, Some(14), 2);
        assert_eq!(known.text(), "Tests · 9 of 14");
        assert_eq!(known.failed.as_deref(), Some("2 failed"));
        assert_eq!(known.share, Some(9. / 14.));
        let unknown = testing(9, None, 0);
        assert_eq!(
            (unknown.text().as_str(), unknown.share),
            ("Tests · 9 done", None)
        );
        assert_eq!(testing(0, None, 0).text(), "Tests · running");
        assert_eq!(testing(0, Some(0), 0).share, None);
        assert_eq!(testing(16, Some(14), 0).text(), "Tests · 16 done");
    }

    #[test]
    fn a_debugging_says_where_it_stands_and_whose_it_is() {
        let stands = debugging(Some("parser.rs:142"), false);
        assert_eq!(stands.text(), "Debugging · paused at parser.rs:142");
        assert_eq!(
            (stands.short.as_str(), stands.tail.as_str()),
            ("Paused · parser.rs", ":142")
        );
        assert!(stands.actions.contains(&LiveRunAction::TakeOver));
        assert_eq!(debugging(None, false).text(), "Debugging · running");
        let taken = debugging(Some("parser.rs:142"), true);
        assert_eq!(taken.text(), "You have control · the agent waits");
        assert!(taken.actions.contains(&LiveRunAction::GiveBack));
        assert!(!taken.actions.contains(&LiveRunAction::TakeOver));
        let built = run(LiveRunId::Debug(1), LiveRunState::Preparing);
        assert_eq!(built.text(), "Debugging · building…");
    }

    #[test]
    fn buttons_shrink_before_they_wrap() {
        let of = |room| LiveFit::of(&[40., 70., 60.], 70., (18., 18., 24., 5.), room);
        assert_eq!(of(288.), LiveFit::Full);
        assert_eq!(of(287.), LiveFit::Words);
        assert_eq!(of(234.), LiveFit::Words);
        assert_eq!(of(233.), LiveFit::Main);
        assert_eq!(of(164.), LiveFit::Main);
        assert_eq!(of(163.), LiveFit::Signs);
    }

    #[test]
    fn the_debugging_comes_first_and_one_gone_leaves_from_its_place() {
        let (one, two, bug) = (LiveRunId::Run(1), LiveRunId::Run(2), LiveRunId::Debug(1));
        let mut runs = [one, two, bug];
        by_need(&mut runs, |id| *id);
        assert_eq!(runs, [bug, one, two]);
        assert_eq!(with_leaving(&[bug, one], &[one, two]), [bug, one, two]);
        assert_eq!(with_leaving(&[bug, one], &[bug]), [bug, one]);
        assert_eq!(with_leaving(&[bug, one], &[]), [bug, one]);
        assert_eq!(with_leaving(&[], &[one]), [one]);
    }
}
