use flux_dap::{DebugError, DebugStatus, StartStep, Stop, StopReason};

use crate::run::for_agents::run_error;

/// How the program is doing, with what to do next.
pub(crate) fn state_words(status: &DebugStatus) -> String {
    const WAIT: &str = "To wait on, use debug_continue_or_step with the action wait";
    match status {
        DebugStatus::Starting(step) => {
            let state = match step {
                StartStep::Installing { .. } => "installing the debugger",
                StartStep::Building => "building",
                StartStep::Connecting => "starting the debugger",
            };
            format!("{state}. {WAIT}")
        }
        DebugStatus::Running => format!("running. {WAIT}"),
        DebugStatus::Paused => "paused".into(),
        DebugStatus::Ended { code: Some(code) } => format!("ended\nexit_code: {code}"),
        DebugStatus::Ended { code: None } => "ended".into(),
        DebugStatus::Failed(DebugError::Canceled) => "canceled".into(),
        DebugStatus::Failed(error) => format!("failed\nerror: {}", debug_error(error)),
    }
}

/// Why a thread stands.
pub(in crate::debug::model::for_agents) fn reason_words(reason: &StopReason) -> &str {
    match reason {
        StopReason::Breakpoint => "breakpoint",
        StopReason::Step => "step",
        StopReason::Pause => "pause",
        StopReason::Exception => "exception",
        StopReason::Entry => "the program begins",
        StopReason::WithOthers => "another thread stopped",
        StopReason::Other(words) if words.trim().is_empty() => "unknown",
        StopReason::Other(words) => words.trim(),
    }
}

/// How a thread is doing.
pub(in crate::debug::model::for_agents) fn thread_words(stop: Option<&Stop>) -> String {
    match stop {
        Some(stop) => format!("paused, {}", reason_words(&stop.reason)),
        None => "running".into(),
    }
}

/// Why there is nothing to debug, and what to do about it.
pub(crate) fn debug_error(error: &DebugError) -> String {
    match error {
        DebugError::NoAdapter => {
            "Flux has no debugger for this command. run_list_configs shows which configurations \
             have one."
                .into()
        }
        DebugError::NotInstalled { adapter, reason } => format!(
            "The debugger {adapter} isn't installed and Flux couldn't install it: {reason}. The \
             user has to install it."
        ),
        DebugError::MissingProgram(program) => {
            format!("{program} isn't on this computer. The user has to install it.")
        }
        DebugError::Run(error) => run_error(error),
        DebugError::Settings(reason) => format!(
            "The settings of the debugger can't be used: {reason}. They are in .flux/debug.toml \
             and in the debug table of the configuration in .flux/run.toml."
        ),
        DebugError::Build { code } => {
            let code = code.map_or_else(String::new, |code| format!(" with exit code {code}"));
            format!("The build failed{code}. debug_get_output has its errors.")
        }
        DebugError::NothingBuilt => {
            "The command builds only libraries: there is no program to debug. Debug a test or \
             another configuration."
                .into()
        }
        DebugError::Several(programs) => format!(
            "The command runs several programs, and one can be debugged at a time: {}. Debug a \
             single test with path and test, or set a breakpoint in the program you need.",
            programs.join(", ")
        ),
        DebugError::Spawn(reason) => format!("The debugger didn't start: {reason}."),
        DebugError::Refused(reason) => format!(
            "The debugger refused to start the program: {reason}. Check the command and its \
             folder."
        ),
        DebugError::Silent(asked) => {
            format!("The debugger didn't answer in time ({asked}). Try once more.")
        }
        DebugError::Lost(last) => match last.trim() {
            "" => "The debugger has quit, and the program with it. Try once more.".into(),
            last => format!("The debugger has quit, and the program with it: {last}."),
        },
        DebugError::Canceled => "It was canceled.".into(),
    }
}

/// `hit_condition` is only a number, with a sign before it or without: the adapters would run
/// anything else as code.
pub(crate) fn is_hit_condition(condition: &str) -> bool {
    let mut signs = [">=", "<=", "==", ">", "<", "=", "%"].iter();
    let number = signs.find_map(|sign| condition.strip_prefix(sign));
    let number = number.unwrap_or(condition).trim();
    !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
}

/// Delve does this as a command of its own instead of evaluating it.
pub(crate) fn is_delve_command(expression: &str) -> bool {
    let mut words = expression.split_whitespace();
    words.next() == Some("dlv") && words.next().is_some()
}

/// The condition of a breakpoint, or one of the expressions in the braces of its message, is such a
/// command.
pub(crate) fn runs_delve_command(condition: Option<&str>, message: Option<&str>) -> bool {
    let parts = message.unwrap_or_default().split('{').skip(1);
    let mut inside = parts.filter_map(|part| part.split('}').next());
    condition.is_some_and(is_delve_command) || inside.any(is_delve_command)
}

#[cfg(test)]
mod tests {
    use flux_run::RunError;

    use super::*;

    #[test]
    fn a_hit_condition_is_a_number_with_a_sign() {
        for condition in ["10", ">= 5", "%2", "== 4"] {
            assert!(is_hit_condition(condition), "{condition}");
        }
        for condition in ["", "=", "1+1", "10; run", "0x20", "-1"] {
            assert!(!is_hit_condition(condition), "{condition}");
        }
    }

    #[test]
    fn the_words_have_nothing_of_the_code() {
        let reason = || "no such file".to_string();
        let errors = [
            DebugError::NoAdapter,
            DebugError::NotInstalled {
                adapter: "delve".into(),
                reason: reason(),
            },
            DebugError::MissingProgram("go".into()),
            DebugError::Run(RunError::TestsNotSelectable),
            DebugError::Settings(reason()),
            DebugError::Build { code: Some(101) },
            DebugError::NothingBuilt,
            DebugError::Several(vec!["a".into(), "b".into()]),
            DebugError::Spawn(reason()),
            DebugError::Refused(reason()),
            DebugError::Silent("launch".into()),
            DebugError::Lost(reason()),
        ];
        for error in errors {
            let name = format!("{error:?}");
            let name = name.split(['(', ' ', '{']).next().unwrap();
            let words = state_words(&DebugStatus::Failed(error.clone()));
            assert!(words.starts_with("failed\nerror: "), "{words}");
            assert!(!words.contains(&format!("{name}(")), "{words}");
            assert!(words.ends_with('.'), "{words}");
        }
        assert_eq!(reason_words(&StopReason::Breakpoint), "breakpoint");
        assert_eq!(reason_words(&StopReason::Other("goto".into())), "goto");
        assert!(state_words(&DebugStatus::Running).contains("action wait"));
    }

    #[test]
    fn a_command_of_delve_hides_in_a_breakpoint_too() {
        let runs = |condition, message| runs_delve_command(condition, message);
        assert!(runs(Some(" dlv config -list"), None));
        assert!(runs(None, Some("at {j.id}: {dlv help}")));
        assert!(!runs(Some("j.id == 1"), Some("see dlv help, {j.id}")));
        assert!(!runs(None, None));
    }
}
