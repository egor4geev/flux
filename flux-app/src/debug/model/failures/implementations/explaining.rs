use flux_dap::{DebugError, DebugStatus};
use flux_lsp::install;

use crate::debug::model::failures::{Failure, WayOut};
use crate::i18n::{tr, trf};
use crate::run::explain;

/// How the session has failed; nothing — it hasn't, or it was the user who stopped it.
pub(crate) fn failure(status: &DebugStatus) -> Option<Failure> {
    let DebugStatus::Failed(error) = status else {
        return None;
    };
    let (title, advice, words, ways): (String, &str, Option<String>, &'static [WayOut]) =
        match error {
            DebugError::Canceled => return None,
            DebugError::NoAdapter => (
                tr("There is no debugger for this command").into(),
                "Flux debugs JavaScript, TypeScript, Python, Rust, Go, C, and C++. For another language, install a plugin with its debugger or describe the debugger in .flux/debug.toml.",
                None,
                &[WayOut::EditConfiguration, WayOut::OpenSettings],
            ),
            DebugError::NotInstalled { adapter, reason } => not_installed(adapter, reason),
            DebugError::MissingProgram(program) => (
                trf("{0} isn’t on this computer", &[program]),
                "Install it, or name another program in the configuration.",
                None,
                &[WayOut::TryAgain, WayOut::EditConfiguration],
            ),
            DebugError::Run(error) => (
                tr("The configuration can’t run").into(),
                "Correct it and try again.",
                Some(explain(error)),
                &[WayOut::EditConfiguration],
            ),
            DebugError::Settings(reason) => (
                tr("The debugger’s settings can’t be read").into(),
                "Correct .flux/debug.toml, or the debug table of the configuration in .flux/run.toml.",
                Some(reason.clone()),
                &[WayOut::OpenSettings, WayOut::TryAgain],
            ),
            DebugError::Build { .. } => (
                tr("The build has failed").into(),
                "Its errors are in the console.",
                None,
                &[WayOut::TryAgain],
            ),
            DebugError::NothingBuilt => (
                tr("There is no program to debug").into(),
                "The command builds only libraries. Choose one that runs a program or a test.",
                None,
                &[WayOut::EditConfiguration],
            ),
            DebugError::Several(programs) => (
                tr("The command runs several programs").into(),
                "One can be debugged at a time. Set a breakpoint in the one you need, or debug a single test.",
                Some(programs.join("\n")),
                &[WayOut::TryAgain, WayOut::EditConfiguration],
            ),
            DebugError::Spawn(reason) => (
                tr("The debugger didn’t start").into(),
                "Try again. If it doesn’t help, check the command of the configuration.",
                Some(reason.clone()),
                &[WayOut::TryAgain, WayOut::EditConfiguration],
            ),
            DebugError::Refused(reason) => (
                tr("The debugger couldn’t start the program").into(),
                "Check the command and the working folder of the configuration.",
                Some(reason.clone()),
                &[WayOut::TryAgain, WayOut::EditConfiguration],
            ),
            DebugError::Silent(asked) => (
                tr("The debugger doesn’t answer").into(),
                "Flux has waited for it and stopped it. Try again.",
                Some(asked.clone()),
                &[WayOut::TryAgain],
            ),
            DebugError::Lost(last) => (
                tr("The debugger has quit").into(),
                "The program it was running has been stopped too.",
                Some(last.clone()),
                &[WayOut::TryAgain],
            ),
        };
    Some(Failure {
        title,
        advice: tr(advice).into(),
        words: words.filter(|words| !words.trim().is_empty()),
        ways,
    })
}

/// The title, what to do about it, the words of the reason and the ways out: they depend on the reason.
fn not_installed(
    adapter: &str,
    reason: &str,
) -> (String, &'static str, Option<String>, &'static [WayOut]) {
    let title = trf("The {0} debugger couldn’t be installed", &[&adapter]);
    match reason {
        install::OFFLINE => (
            title,
            "Check your internet connection and try again.",
            None,
            &[WayOut::TryAgain],
        ),
        install::UNSUPPORTED => (
            title,
            "There is no build of it for this system. Describe another debugger in .flux/debug.toml.",
            None,
            &[WayOut::OpenSettings],
        ),
        _ => (
            title,
            "See why below, then try again.",
            // Flux's own words, not the program's.
            Some(tr(reason).into()),
            &[WayOut::TryAgain],
        ),
    }
}

#[cfg(test)]
mod tests {
    use flux_run::RunError;

    use super::*;

    fn all() -> Vec<DebugError> {
        let text = || "words".to_string();
        vec![
            DebugError::NoAdapter,
            DebugError::NotInstalled {
                adapter: "debugpy".into(),
                reason: text(),
            },
            DebugError::MissingProgram("go".into()),
            DebugError::Run(RunError::InvalidWorkingDir("api".into())),
            DebugError::Settings(text()),
            DebugError::Build { code: Some(101) },
            DebugError::NothingBuilt,
            DebugError::Several(vec!["one".into(), "two".into()]),
            DebugError::Spawn(text()),
            DebugError::Refused(text()),
            DebugError::Silent(text()),
            DebugError::Lost(text()),
        ]
    }

    #[test]
    fn every_failure_says_what_to_do() {
        for error in all() {
            let said = failure(&DebugStatus::Failed(error.clone())).unwrap();
            assert!(!said.title.is_empty() && !said.title.ends_with('.'));
            assert!(said.advice.ends_with('.'), "{error:?}");
            assert!(!said.ways.is_empty(), "{error:?}");
        }
    }

    #[test]
    fn the_words_of_others_are_kept_as_they_are() {
        let said = |error| failure(&DebugStatus::Failed(error)).unwrap().words;
        assert_eq!(
            said(DebugError::Several(vec!["api".into(), "worker".into()])),
            Some("api\nworker".into())
        );
        assert_eq!(said(DebugError::Lost(" \n".into())), None);
        assert_eq!(
            said(DebugError::Run(RunError::InvalidWorkingDir("api".into()))),
            Some("No such working folder: api".into())
        );
    }

    #[test]
    fn what_to_do_depends_on_why_it_isnt_installed() {
        let said = |reason: &str| {
            let (adapter, reason) = ("CodeLLDB".into(), reason.into());
            failure(&DebugStatus::Failed(DebugError::NotInstalled {
                adapter,
                reason,
            }))
            .unwrap()
        };
        let offline = said(install::OFFLINE);
        assert!(offline.advice.contains("internet"), "{offline:?}");
        assert_eq!(
            (offline.ways, offline.words),
            (&[WayOut::TryAgain][..], None)
        );
        let unsupported = said(install::UNSUPPORTED);
        assert_eq!(
            (unsupported.ways, unsupported.words),
            (&[WayOut::OpenSettings][..], None)
        );
        assert_eq!(said(install::NEEDS_GO).words, Some("Needs Go".into()));
    }

    #[test]
    fn what_the_user_has_stopped_has_not_failed() {
        assert_eq!(failure(&DebugStatus::Failed(DebugError::Canceled)), None);
        assert_eq!(failure(&DebugStatus::Ended { code: Some(1) }), None);
    }
}
