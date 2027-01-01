//! Times and states in words.

use std::time::Duration;

use flux_run::{RunState, TestStatus};

use crate::i18n::{Lang, lang, tr, trf};
use crate::run::model::tabs::RunTab;

/// How long a test took: `48 ms`, `1.20 s`.
pub(in crate::run::ui::panel) fn test_time(time: Duration) -> String {
    match time.as_millis() {
        millis @ 0..1000 => trf("{0} ms", &[&millis]),
        _ => run_time(time),
    }
}

/// How long a run took: `0.44 s`, `12.5 s`, `2 min 5 s`; with a comma in Russian.
pub(in crate::run::ui::panel) fn run_time(time: Duration) -> String {
    let seconds = time.as_secs();
    if seconds >= 60 {
        return trf("{0} min {1} s", &[&(seconds / 60), &(seconds % 60)]);
    }
    trf("{0} s", &[&decimal(time.as_secs_f64(), lang())])
}

/// The clock of a run that goes on ticks by whole seconds.
pub(in crate::run::ui::panel) fn running_time(time: Duration) -> String {
    match time.as_secs() {
        seconds @ 0..60 => trf("{0} s", &[&seconds]),
        _ => run_time(time),
    }
}

fn decimal(seconds: f64, lang: Lang) -> String {
    let digits = if seconds < 9.995 { 2 } else { 1 };
    let number = format!("{seconds:.digits$}");
    match lang {
        Lang::En => number,
        Lang::Ru => number.replace('.', ","),
    }
}

/// `Failed · 48 ms`: how a test is doing, for the bar over its output.
pub(in crate::run::ui::panel) fn test_state(status: TestStatus, time: Option<Duration>) -> String {
    let time = time.map_or(String::new(), |time| format!(" · {}", test_time(time)));
    match status {
        TestStatus::Running => trf("Running…{0}", &[&""]),
        TestStatus::Passed => trf("Passed{0}", &[&time]),
        TestStatus::Failed => trf("Failed{0}", &[&time]),
        TestStatus::Skipped => trf("Skipped{0}", &[&""]),
    }
}

/// The same for a whole run: of its tests, or of the program.
pub(in crate::run::ui::panel) fn run_state(tab: &RunTab) -> String {
    let time = format!(" · {}", run_time(tab.time()));
    let tests = tab.is_test();
    match &tab.state {
        RunState::Building | RunState::Running if tab.stopped_at.is_some() => {
            tr("Stopping…").to_string()
        }
        RunState::Building => tr("Building…").to_string(),
        RunState::Running if tests => tr("Tests running…").to_string(),
        RunState::Running => trf("Running…{0}", &[&""]),
        RunState::Failed { .. } => tr("Didn’t start").to_string(),
        _ if tab.is_stopped() && tests => trf("Tests stopped{0}", &[&time]),
        _ if tab.is_stopped() => trf("Stopped{0}", &[&time]),
        _ if tab.is_failed() && tests => trf("Tests failed{0}", &[&time]),
        _ if tab.is_failed() => trf("Ended with an error{0}", &[&time]),
        _ if tab.is_skipped() => trf("Tests skipped{0}", &[&time]),
        _ if tests => trf("Tests passed{0}", &[&time]),
        _ => trf("Ended{0}", &[&time]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_as_people_write_them() {
        let time = |millis| test_time(Duration::from_millis(millis));
        assert_eq!(time(0), "0 ms");
        assert_eq!(time(48), "48 ms");
        assert_eq!(time(1204), "1.20 s");
        assert_eq!(run_time(Duration::from_millis(440)), "0.44 s");
        assert_eq!(run_time(Duration::from_millis(12_540)), "12.5 s");
        assert_eq!(run_time(Duration::from_millis(9_999)), "10.0 s");
        assert_eq!(run_time(Duration::from_secs(125)), "2 min 5 s");
        assert_eq!(running_time(Duration::from_millis(3_900)), "3 s");
        assert_eq!(decimal(0.44, Lang::Ru), "0,44");
    }

    #[test]
    fn a_state_has_a_time_when_the_runner_told_it() {
        let time = Some(Duration::from_millis(48));
        assert_eq!(test_state(TestStatus::Failed, time), "Failed · 48 ms");
        assert_eq!(test_state(TestStatus::Passed, None), "Passed");
    }
}
