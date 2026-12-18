//! Claude around the editor (part 9.2): Explain, Fix and the other ready requests — from the
//! editor's context menu (Claude ▸), ⌥↵, the problem popup (hover, F2), the palette — each start a
//! new session with the request sent at once (the author's choice, as AI Actions of JetBrains AI
//! Assistant); "Send to Claude" of the tree and the tabs and files dropped on a chat go into the
//! current chat's message as mentions.
//!
//! A request is written in the language of the interface (the author's is Russian) and names the
//! code as the CLI reads it: `@src/main.rs#L12-20` — the selected lines; without a selection, the
//! whole file (Explain, Find Problems, Write Tests), the caret's line (Add Documentation) or the
//! problems on it (Fix). The session is named after the request ("Explain main.rs:12–20").

use std::path::{Path, PathBuf};

use flux_agent::UserInput;
use gpui::{
    Action, App, Context, Div, Entity, EntityId, InteractiveElement, SharedString, Window, actions,
};

use crate::agents;
use crate::editor::Editor;
use crate::editor::diagnostics::Severity;
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

pub(crate) use crate::agents::model::fix_request::{Ask, Code, Problem, Request, request};

actions!(
    claude,
    [
        /// The selection (or the file) explained, in a new session.
        ExplainWithClaude,
        /// The problems in the selection (or on the caret's line) fixed, in a new session.
        FixWithClaude,
        /// The selection (or the file) reviewed for bugs, in a new session.
        FindProblemsWithClaude,
        /// Tests written for the selection (or the file), in a new session.
        WriteTestsWithClaude,
        /// Documentation written for the selection (or the declaration on the caret's line), in a
        /// new session.
        DocumentWithClaude,
    ]
);

/// Files and folders go into the current chat's message as mentions (`@src/main.rs`,
/// `@src/ui/`): "Send to <agent>" of the tree and the tabs.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct SendPathsToClaude(pub Vec<PathBuf>);

/// Starts a new session with a specific agent (`agent_id`) and pre-fills the selection (or file)
/// mention in its composer ("Run in <Agent>…").
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct SendSelectionToAgent(pub String);

/// Problems picked in the editor (the hover, F2) fixed by the default agent, in a new session.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct FixProblemsWithClaude {
    /// The file (absolute).
    pub path: PathBuf,
    pub problems: Vec<Problem>,
}

/// Shows a session's chat: the "Show" of its notification.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct ShowSession(pub EntityId);

/// Types a command into a new terminal without running it (installing Claude Code).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct TypeInTerminal(pub String);

/// Why a session's process stopped: its last output in a dialog (an error card's "Details").
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct ShowExitDetails {
    pub title: String,
    pub output: String,
}

/// Opens a new draft session for a specific registered agent ID (`"claude"`, `"gemini"`, …).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude, no_json)]
pub struct NewSessionWithAgent(pub String);

/// The model picker's choice; `None` — the account's default.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude_composer, no_json)]
pub struct ChooseModel {
    pub value: Option<SharedString>,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude_composer, no_json)]
pub struct ChooseEffort {
    pub effort: SharedString,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude_composer, no_json)]
pub struct ChooseMode {
    pub mode: SharedString,
}

/// Switches a pre-start draft session to another registered agent (`"claude"`, `"gemini"`, …).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude_composer, no_json)]
pub struct ChooseAgent {
    pub agent_id: SharedString,
}

/// A plugin's action at the selected session (API 0.6, its `[[claude-actions]]`): «Продолжить в
/// Telegram». Only that plugin hears the choice ([`crate::agents::hub::run_action`]).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude_console, no_json)]
pub struct PluginAction {
    pub plugin: String,
    pub action: String,
}

/// 1–9: the selected session's question gets that option.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude_console, no_json)]
pub struct AnswerOption(pub usize);

/// The number keys: the n-th row (zero-based), as in the CLI.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude_cards, no_json)]
pub struct PickRow(pub usize);

/// Substitutes `{agent}` in a plugin manifest title or description with the active default
/// agent's short name (`"Gemini"`, `"Claude"`), or a localized generic fallback (`"an agent"` /
/// `"агентом"`) when no agent is enabled.
pub fn substitute_agent(text: &str, cx: &App) -> String {
    if !text.contains("{agent}") {
        return text.to_string();
    }
    let name = crate::base::agent_registry::default_agent_name(cx);
    substitute_agent_name(text, name.as_deref())
}

/// Pure helper for [`substitute_agent`].
pub fn substitute_agent_name(text: &str, agent: Option<&str>) -> String {
    if !text.contains("{agent}") {
        return text.to_string();
    }
    match agent {
        Some(name) => text.replace("{agent}", name),
        None => text.replace("{agent}", tr("an agent")),
    }
}

/// The file of `editor` as the CLI reads it: relative to `root`, absolute outside it.
pub fn cli_path(path: &Path, root: Option<&Path>) -> String {
    root.and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// The selected lines of `editor` (1-based, inclusive); a selection ending at the start of a line
/// doesn't take that line. `None` — nothing selected.
pub fn selected_lines(editor: &Editor) -> Option<(usize, usize)> {
    let selection = editor.document.selection().primary();
    let (start, end) = (selection.from(), selection.to());
    if start == end {
        return None;
    }
    let text = editor.document.text();
    let first = text.char_to_line(start) + 1;
    let last = text.char_to_line(end.saturating_sub(1).max(start)) + 1;
    Some((first, last))
}

/// The caret's line (1-based).
fn caret_line(editor: &Editor) -> usize {
    let text = editor.document.text();
    let head = editor
        .document
        .selection()
        .primary()
        .head
        .min(text.len_chars());
    text.char_to_line(head) + 1
}

/// The problems Fix takes: in the selected lines, else on the caret's line; hints aren't.
pub fn problems_here(editor: &Editor) -> Vec<Problem> {
    let text = editor.document.text();
    let (first, last) = selected_lines(editor).unwrap_or_else(|| {
        let line = caret_line(editor);
        (line, line)
    });
    let start = text.line_to_char(first - 1);
    let end = if last < text.len_lines() {
        text.line_to_char(last)
    } else {
        text.len_chars()
    };
    editor
        .diagnostics
        .in_range(start..end)
        .into_iter()
        .filter(|diagnostic| diagnostic.severity != Severity::Hint)
        .map(|diagnostic| Problem::of(diagnostic, editor))
        .collect()
}

/// The lines a request about `editor`'s code names: the selection's, else what fits the request.
fn lines_for(ask: Ask, editor: &Editor, problems: &[Problem]) -> Option<(usize, usize)> {
    if let Some(lines) = selected_lines(editor) {
        return Some(lines);
    }
    match ask {
        Ask::Explain | Ask::FindProblems | Ask::WriteTests => None,
        Ask::Document => Some((caret_line(editor), caret_line(editor))),
        Ask::Fix => {
            let first = problems.iter().map(|problem| problem.line).min()?;
            let last = problems.iter().map(|problem| problem.line).max()?;
            Some((first, last))
        }
    }
}

pub fn init(_cx: &mut App) {}

/// The handlers of the window (registered while Claude Code is on).
pub fn actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &ExplainWithClaude, window, cx| {
        ask_about_editor(this, Ask::Explain, window, cx)
    }))
    .on_action(cx.listener(|this, _: &FixWithClaude, window, cx| {
        ask_about_editor(this, Ask::Fix, window, cx)
    }))
    .on_action(cx.listener(|this, _: &FindProblemsWithClaude, window, cx| {
        ask_about_editor(this, Ask::FindProblems, window, cx)
    }))
    .on_action(cx.listener(|this, _: &WriteTestsWithClaude, window, cx| {
        ask_about_editor(this, Ask::WriteTests, window, cx)
    }))
    .on_action(cx.listener(|this, _: &DocumentWithClaude, window, cx| {
        ask_about_editor(this, Ask::Document, window, cx)
    }))
    .on_action(
        cx.listener(|this, action: &FixProblemsWithClaude, window, cx| {
            let root = this.root().map(Path::to_path_buf);
            let first = action.problems.iter().map(|problem| problem.line).min();
            let last = action.problems.iter().map(|problem| problem.line).max();
            let code = Code {
                path: cli_path(&action.path, root.as_deref()),
                lines: first.zip(last),
            };
            if let Some(request) = request(Ask::Fix, &code, &action.problems) {
                send(this, request, window, cx);
            }
        }),
    )
    .on_action(cx.listener(|this, action: &SendPathsToClaude, window, cx| {
        let root = this.root().map(Path::to_path_buf);
        let mentions = action
            .0
            .iter()
            .map(|path| path_mention(path, root.as_deref()))
            .collect();
        this.send_mentions_to_claude(mentions, window, cx);
    }))
    .on_action(
        cx.listener(|this, action: &SendSelectionToAgent, window, cx| {
            this.send_selection_to_agent(&action.0, window, cx);
        }),
    )
}

/// `@src/main.rs`, `@src/ui/` (a folder), `@"My Notes/a.md"` (with spaces).
pub fn path_mention(path: &Path, root: Option<&Path>) -> String {
    let mut shown = cli_path(path, root);
    if path.is_dir() && !shown.ends_with('/') {
        shown.push('/');
    }
    if shown.chars().any(char::is_whitespace) {
        format!("@\"{shown}\"")
    } else {
        format!("@{shown}")
    }
}

/// A request about the active document's selection, in a new session.
fn ask_about_editor(
    workspace: &mut Workspace,
    ask: Ask,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(editor) = workspace.active_editor() else {
        return;
    };
    let root = workspace.root().map(Path::to_path_buf);
    let request = {
        let editor = editor.read(cx);
        let Some(path) = editor.document.path() else {
            let agent_name = crate::base::agent_registry::default_agent_name(cx)
                .unwrap_or_else(|| tr("the agent").to_string());
            workspace.show_message(
                trf(
                    "Save the file first: {0} reads it from the disk",
                    &[&agent_name],
                )
                .into(),
                cx,
            );
            return;
        };
        let problems = if ask == Ask::Fix {
            problems_here(editor)
        } else {
            Vec::new()
        };
        if ask == Ask::Fix && problems.is_empty() {
            workspace.show_message(tr("No problems here").into(), cx);
            return;
        }
        let code = Code {
            path: cli_path(path, root.as_deref()),
            lines: lines_for(ask, editor, &problems),
        };
        request(ask, &code, &problems)
    };
    if let Some(request) = request {
        send(workspace, request, window, cx);
    }
}

/// The request goes to a new session, named after it.
fn send(
    workspace: &mut Workspace,
    request: Request,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let input = UserInput {
        text: request.text,
        images: Vec::new(),
        priority: None,
    };
    if let Some(session) = workspace.ask_claude(input, window, cx) {
        name_session(&session, request.title, cx);
    }
}

fn name_session(
    session: &Entity<crate::agents::session::ClaudeSession>,
    title: String,
    cx: &mut App,
) {
    session.update(cx, |session, cx| session.rename(title, cx));
}

/// Whether the Claude items of the menus are offered.
pub fn offered(cx: &App) -> bool {
    agents::enabled(cx)
}

/// The action of a ready request.
pub fn action_of(ask: Ask) -> Box<dyn Action> {
    match ask {
        Ask::Explain => Box::new(ExplainWithClaude),
        Ask::Fix => Box::new(FixWithClaude),
        Ask::FindProblems => Box::new(FindProblemsWithClaude),
        Ask::WriteTests => Box::new(WriteTestsWithClaude),
        Ask::Document => Box::new(DocumentWithClaude),
    }
}

/// The short menu label of a ready request (inside the default agent's submenu).
pub fn short_label_of(ask: Ask) -> &'static str {
    match ask {
        Ask::Explain => tr("Explain"),
        Ask::Fix => tr("Fix"),
        Ask::FindProblems => tr("Find Problems"),
        Ask::WriteTests => tr("Write Tests"),
        Ask::Document => tr("Add Documentation"),
    }
}

/// The menu/button label of a ready request naming `agent_name` (outside the submenu: ⌥↵, hover,
/// command palette).
pub fn label_for(ask: Ask, agent_name: &str) -> String {
    match ask {
        Ask::Explain => trf("Explain with {0}", &[&agent_name]),
        Ask::Fix => trf("Fix with {0}", &[&agent_name]),
        Ask::FindProblems => trf("Find Problems with {0}", &[&agent_name]),
        Ask::WriteTests => trf("Write Tests with {0}", &[&agent_name]),
        Ask::Document => trf("Add Documentation with {0}", &[&agent_name]),
    }
}

/// Label for sending a file or folder to the default agent (tree & tab context menus).
pub fn send_to_default_label(cx: &App) -> String {
    match crate::base::agent_registry::default_agent_name(cx) {
        Some(name) => trf("Send to {0}", &[&name]),
        None => tr("Connect an agent…").to_string(),
    }
}
