//! The editor's actions with fields: the language servers' Configure, Restart, Stop and Show Log,
//! named from notifications and the servers popup. Their handlers live with the servers' settings
//! and popup.

use gpui::Action;

use crate::lsp::ServerKey;

/// "Configure…" of a server from a notification about it: `settings.json` at its key.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = language_server, no_json)]
pub struct ConfigureServer {
    pub name: String,
}

/// Restart (or start) a server: from its row, a notification.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = language_server, no_json)]
pub struct RestartServer(pub ServerKey);

/// Stop a server until it is started in the popup.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = language_server, no_json)]
pub struct StopServer(pub ServerKey);

/// "Show Log": the server's log in a tab.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = language_server, no_json)]
pub struct ShowServerLog(pub ServerKey);

use crate::api::DiffSide;
use crate::diagnostics::Problem;
use crate::model::code_actions::ServerFix;
use std::path::PathBuf;

/// Opens a file in a tab of the active window (e.g. a relative link from Markdown preview).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = editor, no_json)]
pub struct OpenFile(pub PathBuf);

/// A diff tab comparing a file at two revisions (or a revision and the working copy): stash
/// files, Compare with Current, Show Diff with Working Tree, blame annotations.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct OpenCompareDiff {
    pub repo: usize,
    /// The file (absolute) as the working tree has it.
    pub path: PathBuf,
    pub left: DiffSide,
    pub right: DiffSide,
}

/// Problems picked in the editor (the hover, F2) fixed by the default agent, in a new session.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct FixProblemsWithClaude {
    /// The file (absolute).
    pub path: PathBuf,
    pub problems: Vec<Problem>,
}

/// A server's quick fix picked in the hover: applied as if from the context actions.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = editor, no_json)]
pub struct RunServerFix(pub ServerFix);
