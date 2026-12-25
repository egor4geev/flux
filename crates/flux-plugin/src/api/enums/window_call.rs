//! The calls the window does the work of.

use crate::api::agent::SessionSpec;
use crate::api::contexts::ContextRef;
use crate::api::diagnostics::Diagnostic;
use crate::api::git::CommitTemplate;
use crate::api::links::LinkPattern;
use crate::api::review::Proposal;
use crate::api::terminal::TerminalOptions;

/// The calls the window does the work of. Ids of terminals are the window's (it opens them); ids
/// of proposals are the plugin's own (as notifications'). The window checks that a terminal or a
/// proposal is the plugin's own; paths are relative to the project root or absolute.
#[derive(Debug, Clone, PartialEq)]
pub enum WindowCall {
    /// `editors.close` → `Done`.
    CloseEditor(u64),
    /// `terminal.open` → `Opened`.
    OpenTerminal(TerminalOptions),
    /// `terminal.send-text` → `Done`.
    SendText { terminal: u64, text: String },
    /// `terminal.show` → `Done`.
    ShowTerminal { terminal: u64, focus: bool },
    /// `terminal.close`: no reply.
    CloseTerminal(u64),
    /// `review.propose` → `Done` (the tab opened, or why not); the answer comes later as
    /// `proposal-answered`.
    Propose { id: u64, proposal: Proposal },
    /// `review.withdraw`: no reply.
    Withdraw(u64),
    /// `git.repositories` → `Repositories`.
    Repositories,
    /// `git.status` → `Changes`.
    GitStatus,
    /// `git.diff` → `Text`.
    GitDiff(String),
    /// `diagnostics.get` → `Diagnostics`.
    Diagnostics(Option<String>),
    /// `diagnostics.publish`: no reply.
    PublishDiagnostics {
        path: String,
        diagnostics: Vec<Diagnostic>,
    },
    /// `diagnostics.clear`: no reply.
    ClearDiagnostics,
    /// `system.open-url` (the scheme is checked already): no reply.
    OpenUrl(String),
    /// `system.copy-text`: no reply.
    CopyText(String),
    /// `system.open-file` (`reveal` false) and `system.show-file` (API 0.5): an absolute path
    /// without "..", there (checked); Flux opens it only when it is in the plugin's data folder or
    /// the user gave it to the plugin. No reply.
    OpenFile { path: String, reveal: bool },
    /// `system.open-settings`: Settings on the plugin's page; no reply.
    OpenSettings,
    /// `git.branches` (the work tree's root) → `Branches`.
    GitBranches(String),
    /// `git.new-branch` (`project = "write"` checked): no reply; how it ended goes back as
    /// `Event::GitDone(id, …)` — after Flux's own questions (Smart Checkout) and messages.
    /// `quiet` — `new-branch-quietly` (API 0.6): nothing is asked; local changes in the way make
    /// it fail, and nothing changes.
    GitNewBranch {
        id: u64,
        root: String,
        name: String,
        start: Option<String>,
        quiet: bool,
    },
    /// `git.checkout`: as `GitNewBranch` (`quiet` — `checkout-quietly`).
    GitCheckout {
        id: u64,
        root: String,
        branch: String,
        quiet: bool,
    },
    /// `git.set-commit-template`: no reply.
    SetCommitTemplate(Option<CommitTemplate>),
    /// `links.set-patterns` → `Done` (an error names a regex that doesn't compile).
    SetLinkPatterns(Vec<LinkPattern>),
    /// `links.describe`: the tooltip of a hovered link (`Event::LinkHovered`); no reply.
    DescribeLink {
        request: u64,
        markdown: Option<String>,
    },
    /// `claude.new-session` (the `claude` permission checked) → `Session`.
    NewClaudeSession(SessionSpec),
    /// `agent.open-chats` (API 0.12; the `agent` permission checked) → `Chats`.
    OpenChats,
    /// `agent.add-to-draft` (API 0.12; the `agent` permission checked) → `Done`.
    AddToDraft { chat: String, text: String },
    /// `contexts.switch` → `Done`. The keys are the plugin's own: the window keeps them apart
    /// from other plugins' and the user's.
    SwitchContext {
        save: Option<ContextRef>,
        load: Option<String>,
    },
    /// `contexts.remove`: no reply.
    RemoveContext(String),
}
