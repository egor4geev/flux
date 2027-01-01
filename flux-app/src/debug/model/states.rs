//! What is said of a session in a word or two: in its panel, in the title bar.

use flux_dap::{DebugAdapter, DebugError, DebugStatus, StartStep, Stop, StopReason};

use crate::i18n::{tr, trf};

/// What js-debug says at a `debugger;` line. Its reason is the one of the Pause button.
const DEBUGGER_LINE: &str = "Paused on debugger statement";

/// `stop` — why the thread in front stands; `adapter` — the debugger's own name, [`adapter_name`].
pub(crate) fn state(status: &DebugStatus, stop: Option<&Stop>, adapter: &str) -> String {
    match status {
        DebugStatus::Starting(step) => starting(step, adapter),
        DebugStatus::Running => tr("Executing").into(),
        DebugStatus::Paused => match stop.and_then(reason) {
            Some(reason) => trf("Paused · {0}", &[&reason]),
            None => tr("Paused").into(),
        },
        DebugStatus::Ended { code: Some(code) } => trf("Finished · code {0}", &[code]),
        DebugStatus::Ended { code: None } | DebugStatus::Failed(DebugError::Canceled) => {
            tr("Finished").into()
        }
        DebugStatus::Failed(_) => tr("Error").into(),
    }
}

/// What goes on before the program runs.
fn starting(step: &StartStep, adapter: &str) -> String {
    match step {
        // The installer's own words are in English and about its files.
        StartStep::Installing { fraction, .. } => match fraction {
            Some(fraction) => {
                let percent = (fraction.clamp(0., 1.) * 100.).round() as u32;
                trf("Installing {0}… {1}%", &[&adapter, &percent])
            }
            None => trf("Installing {0}…", &[&adapter]),
        },
        StartStep::Building => tr("Building…").into(),
        StartStep::Connecting => tr("Starting the debugger…").into(),
    }
}

/// The debugger's name without its languages: `debugpy` of `Python · debugpy`.
pub(crate) fn adapter_name(adapter: &DebugAdapter) -> &str {
    let name = adapter.name.rsplit('·').next().unwrap_or_default().trim();
    match name.is_empty() {
        true => &adapter.id,
        false => name,
    }
}

/// Why a thread stands; nothing — there is nothing to add to «Paused».
fn reason(stop: &Stop) -> Option<String> {
    let words = match &stop.reason {
        StopReason::Pause if stop.text.as_deref() == Some(DEBUGGER_LINE) => "debugger statement",
        StopReason::Breakpoint => "breakpoint",
        StopReason::Step => "step",
        StopReason::Pause => "by request",
        StopReason::Exception => "exception",
        StopReason::Entry => "start of the program",
        StopReason::WithOthers => return None,
        StopReason::Other(words) if words.trim().is_empty() => return None,
        StopReason::Other(words) => return Some(words.clone()),
    };
    Some(tr(words).into())
}

/// The words of an exception itself: that the program stands at one is told by [`state`].
pub(crate) fn exception_words(text: &str) -> &str {
    let text = text.trim();
    let bare = text.strip_prefix("Paused on exception");
    bare.map_or(text, |rest| rest.trim_start_matches([':', ' ']))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paused(reason: StopReason) -> String {
        let stop = Stop {
            reason,
            text: None,
            breakpoints: Vec::new(),
        };
        state(&DebugStatus::Paused, Some(&stop), "debugpy")
    }

    #[test]
    fn a_pause_says_why() {
        assert_eq!(paused(StopReason::Breakpoint), "Paused · breakpoint");
        assert_eq!(paused(StopReason::Pause), "Paused · by request");
        assert_eq!(paused(StopReason::Other("goto".into())), "Paused · goto");
        assert_eq!(paused(StopReason::Other(" ".into())), "Paused");
        assert_eq!(paused(StopReason::WithOthers), "Paused");
        assert_eq!(state(&DebugStatus::Paused, None, "debugpy"), "Paused");
        let line = Stop {
            reason: StopReason::Pause,
            text: Some(DEBUGGER_LINE.into()),
            breakpoints: Vec::new(),
        };
        let words = state(&DebugStatus::Paused, Some(&line), "js-debug");
        assert_eq!(words, "Paused · debugger statement");
    }

    #[test]
    fn an_exception_is_told_once() {
        let words = "Paused on exception: Error: no stock for order 4";
        assert_eq!(exception_words(words), "Error: no stock for order 4");
        assert_eq!(exception_words("Paused on exception"), "");
        // Another reason is news, and so is what others say.
        let rejection = "Paused on promise rejection: Error: no stock";
        assert_eq!(exception_words(rejection), rejection);
        assert_eq!(exception_words(" division by zero\n"), "division by zero");
    }

    #[test]
    fn an_end_without_a_code_has_no_zero() {
        let ended = |code| state(&DebugStatus::Ended { code }, None, "debugpy");
        assert_eq!(ended(Some(9)), "Finished · code 9");
        assert_eq!(ended(None), "Finished");
        let failed = DebugStatus::Failed(DebugError::NoAdapter);
        assert_eq!(state(&failed, None, "debugpy"), "Error");
    }

    #[test]
    fn an_installation_counts_to_a_hundred() {
        let installing = |fraction| {
            let text = "Unpacking a.vsix".into();
            starting(&StartStep::Installing { text, fraction }, "CodeLLDB")
        };
        assert_eq!(installing(Some(0.404)), "Installing CodeLLDB… 40%");
        assert_eq!(installing(Some(7.)), "Installing CodeLLDB… 100%");
        assert_eq!(installing(None), "Installing CodeLLDB…");
    }

    #[test]
    fn a_debugger_is_called_by_its_name() {
        let ours = flux_dap::AdapterRegistry::default();
        let mut adapter = ours.get("debugpy").unwrap().clone();
        adapter.name = "Python · debugpy".into();
        assert_eq!(adapter_name(&adapter), "debugpy");
        adapter.name = "PHP".into();
        assert_eq!(adapter_name(&adapter), "PHP");
        adapter.name = " · ".into();
        assert_eq!(adapter_name(&adapter), "debugpy");
    }
}
