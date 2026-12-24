//! A finding by the facts, one function per check.

use crate::agents::CliState;
use crate::app::model::diagnostics::Finding;
use crate::base::settings::FileError;
use crate::editor::lsp::{StatusLine, Tone};
use crate::i18n::{tr, trf};

/// `settings.json`: whether Flux reads it, and the line it stopped at.
pub(crate) fn settings_file(error: Option<&FileError>) -> Finding {
    match error {
        None => Finding::Good(tr("Reads fine").to_string()),
        Some(FileError { line: 0, .. }) => Finding::Broken(tr("Can't be read").to_string()),
        Some(FileError { line, .. }) => Finding::Broken(trf("Error on line {0}", &[line])),
    }
}

/// The network, by the catalog of plugins: `fresh` — read in this run, not from the disk.
pub(crate) fn catalog(loading: bool, fresh: bool, error: Option<&str>) -> Finding {
    match error {
        _ if loading => Finding::Checking,
        Some(reason) => Finding::Broken(first_line(reason)),
        None if fresh => Finding::Good(tr("Within reach").to_string()),
        None => Finding::Unknown,
    }
}

/// Git: `version` — what it said when asked in this run, `asking` — it is being asked, `repository` — the
/// project has one (so Git runs).
pub(crate) fn git(
    version: Option<&Result<String, String>>,
    asking: bool,
    repository: bool,
) -> Finding {
    match version {
        _ if asking => Finding::Checking,
        Some(Err(reason)) => Finding::Broken(first_line(reason)),
        _ if !repository => Finding::Attention(tr("No repository in the project").to_string()),
        Some(Ok(version)) => Finding::Good(version.clone()),
        None => Finding::Good(tr("Works").to_string()),
    }
}

/// An agent's program; the account it is signed in with isn't told.
pub(crate) fn agent(state: Option<&CliState>) -> Finding {
    match state {
        None | Some(CliState::Checking) => Finding::Checking,
        Some(CliState::Missing) => Finding::Attention(tr("Not installed").to_string()),
        Some(CliState::SignedOut { .. }) => Finding::Attention(tr("Signed out").to_string()),
        Some(CliState::NoGitBash) => Finding::Attention(tr("Needs Git Bash").to_string()),
        Some(CliState::Failed(reason)) => Finding::Broken(first_line(reason)),
        Some(CliState::Ready { version, .. }) => Finding::Good(version.clone()),
    }
}

/// The language servers, by the most important thing the status bar would say of them all.
pub(crate) fn servers(line: Option<&StatusLine>) -> Finding {
    let Some(line) = line else {
        return Finding::Unknown;
    };
    let text = line.text().to_string();
    match line.tone() {
        Tone::Quiet => Finding::Good(text),
        Tone::Warning => Finding::Attention(text),
        Tone::Error => Finding::Broken(text),
    }
}

/// A reason in one line: what a program printed may go on for a page.
fn first_line(reason: &str) -> String {
    let line = reason.lines().map(str::trim).find(|line| !line.is_empty());
    line.unwrap_or(tr("Doesn't answer")).to_string()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn good(text: &str) -> Finding {
        Finding::Good(text.to_string())
    }

    fn attention(text: &str) -> Finding {
        Finding::Attention(text.to_string())
    }

    fn broken(text: &str) -> Finding {
        Finding::Broken(text.to_string())
    }

    #[test]
    fn the_settings_file_tells_where_it_breaks() {
        let error = |line| FileError {
            message: "expected `,`".to_string(),
            line,
            column: 3,
        };
        assert_eq!(settings_file(None), good("Reads fine"));
        assert_eq!(settings_file(Some(&error(14))), broken("Error on line 14"));
        // The file itself couldn't be read.
        assert_eq!(settings_file(Some(&error(0))), broken("Can't be read"));
    }

    #[test]
    fn a_catalog_from_the_disk_says_nothing_of_the_network() {
        assert_eq!(catalog(false, false, None), Finding::Unknown);
        assert_eq!(catalog(false, true, None), good("Within reach"));
        assert_eq!(
            catalog(false, true, Some("No connection\nto github.com")),
            broken("No connection")
        );
        // Asked again: neither the old answer nor the old error.
        assert_eq!(
            catalog(true, true, Some("No connection")),
            Finding::Checking
        );
    }

    #[test]
    fn git_works_without_being_asked_in_a_repository() {
        let version = Ok("2.51.0".to_string());
        let missing = Err("git isn't installed".to_string());
        assert_eq!(git(None, false, true), good("Works"));
        assert_eq!(git(Some(&version), false, true), good("2.51.0"));
        assert_eq!(git(Some(&version), true, true), Finding::Checking);
        let none = attention("No repository in the project");
        assert_eq!(git(None, false, false), none);
        assert_eq!(git(Some(&version), false, false), none);
        assert_eq!(
            git(Some(&missing), false, false),
            broken("git isn't installed")
        );
    }

    #[test]
    fn an_agent_shows_its_version_and_not_the_account() {
        let ready = CliState::Ready {
            executable: PathBuf::from("/Users/someone/bin/claude"),
            version: "2.1.0".to_string(),
            account: Some("someone@example.com".to_string()),
        };
        assert_eq!(agent(Some(&ready)), good("2.1.0"));
        let out = CliState::SignedOut {
            executable: PathBuf::from("/Users/someone/bin/codex"),
            version: None,
        };
        assert_eq!(agent(Some(&out)), attention("Signed out"));
        assert_eq!(agent(Some(&CliState::Missing)), attention("Not installed"));
        assert_eq!(agent(None), Finding::Checking);
        let silent = CliState::Failed("  \n".to_string());
        assert_eq!(agent(Some(&silent)), broken("Doesn't answer"));
    }
}
