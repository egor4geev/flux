use std::fmt::Write as _;
use std::path::Path;

use flux_run::{Failure, RunError, RunState};

use crate::run::api::StoppedBy;
use crate::run::model::tabs::RunTab;

/// How a run is doing.
pub(crate) fn state_words(run: &RunTab) -> String {
    if run.stopped_at.is_some() {
        if run.is_active() {
            return "stopping".into();
        }
        return match run.stopped_by {
            StoppedBy::Person => "stopped by the user. Don't start it again unless they ask for it",
            StoppedBy::Agent => "stopped by the agent that started it",
            StoppedBy::Timeout => "stopped by Flux: the tests took longer than timeout_seconds",
        }
        .into();
    }
    match &run.state {
        RunState::Idle => "not started".into(),
        RunState::Building => "building".into(),
        RunState::Running => "running".into(),
        RunState::Failed { error } => format!("didn't start\nerror: {}", run_error(error)),
        RunState::Exited { code: Some(code) } => format!("ended\nexit_code: {code}"),
        RunState::Exited { code: None } => "ended without an exit code".into(),
    }
}

/// The run and, of tests, how many are where.
pub(crate) fn summary(run: &RunTab) -> String {
    let mut text = format!("run_id: {}\nstate: {}", run.serial, state_words(run));
    if let Some(tests) = &run.tests {
        let counts = tests.counts();
        let _ = write!(
            text,
            "\npassed: {}\nfailed: {}\nskipped: {}",
            counts.passed, counts.failed, counts.skipped
        );
        if counts.running > 0 {
            let _ = write!(text, "\nrunning: {}", counts.running);
        }
    }
    text
}

/// The tests that failed, each with its place and message, as many as `room` bytes hold, but one at
/// least. Reads the project's files.
pub(crate) fn failures(failed: &[Failure], root: &Path, room: usize) -> String {
    let mut text = String::new();
    for (told, failure) in failed.iter().enumerate() {
        let next = flux_run::failure_snapshot(failure, root).text;
        if told > 0 && text.len() + next.len() > room {
            let _ = writeln!(
                text,
                "{} more failed. run_get_output with test has the output of one.",
                failed.len() - told
            );
            break;
        }
        let _ = writeln!(text, "{}\n", next.trim_end());
    }
    text
}

/// Why something doesn't run, and what to do about it.
pub(crate) fn run_error(error: &RunError) -> String {
    match error {
        RunError::EmptyCommand => {
            "The configuration has no command. Give it one in .flux/run.toml.".into()
        }
        RunError::InvalidCommandSyntax(command) => {
            format!("The command can't be read: {command}. Check its quotes in .flux/run.toml.")
        }
        RunError::TestsNotSelectable => {
            "Flux can't run single tests of this command. Run the whole configuration by its \
             config_id."
                .into()
        }
        RunError::InvalidWorkingDir(folder) => format!(
            "The configuration's folder doesn't exist: {folder}. Correct cwd in .flux/run.toml."
        ),
        RunError::InvalidToml(reason) => {
            format!(".flux/run.toml can't be read: {reason}. Correct it and try again.")
        }
        RunError::Io(reason) => format!("A file of the run can't be read or written: {reason}."),
        RunError::SpawnFailed(reason) => format!(
            "The program didn't start: {reason}. Check that it is installed and that the command \
             is right."
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use flux_run::RunConfig;

    use super::*;
    use crate::run::api::RunRequest;

    fn run(state: RunState) -> RunTab {
        let config = RunConfig::new_project("id", "demo");
        let mut run = RunTab::new(3, RunRequest::configuration(config));
        run.state = state;
        run
    }

    #[test]
    fn whoever_stopped_a_run_is_named_once_it_has_ended() {
        let mut stopped = run(RunState::Running);
        assert_eq!(summary(&stopped), "run_id: 3\nstate: running");
        stopped.stopped_at = Some(Instant::now());
        assert_eq!(state_words(&stopped), "stopping");
        stopped.state = RunState::Exited { code: Some(130) };
        assert!(state_words(&stopped).starts_with("stopped by the user. Don't start it again"));
        stopped.stopped_by = StoppedBy::Timeout;
        assert!(state_words(&stopped).contains("timeout_seconds"));
        stopped.stopped_by = StoppedBy::Agent;
        assert!(state_words(&stopped).contains("by the agent"));
    }

    #[test]
    fn the_words_have_nothing_of_the_code() {
        let exited = |code| state_words(&run(RunState::Exited { code }));
        assert_eq!(exited(Some(0)), "ended\nexit_code: 0");
        assert_eq!(exited(None), "ended without an exit code");
        let errors = [
            RunError::EmptyCommand,
            RunError::InvalidCommandSyntax("a \"b".into()),
            RunError::TestsNotSelectable,
            RunError::InvalidWorkingDir("/none".into()),
            RunError::InvalidToml("line 3".into()),
            RunError::Io("denied".into()),
            RunError::SpawnFailed("no such file".into()),
        ];
        for error in errors {
            let name = format!("{error:?}");
            let name = name.split(['(', ' ']).next().unwrap();
            let words = state_words(&run(RunState::Failed {
                error: error.clone(),
            }));
            assert!(words.starts_with("didn't start\nerror: "), "{words}");
            assert!(!words.contains(name) && words.ends_with('.'), "{words}");
        }
    }
}
