//! The window's interfaces: the terminal, review, git, diagnostics, the picker, links, the agent,
//! contexts.

use crate::api::bindings::flux::plugin::{
    agent, contexts, diagnostics, git, links, picker, review, terminal,
};
use crate::host::no_answer;
use crate::runtime::{HostCall, State, WindowCall, WindowReply};

impl terminal::Host for State {
    fn open(&mut self, options: terminal::TerminalOptions) -> Result<u64, String> {
        self.host.require_terminal()?;
        match self.host.window(WindowCall::OpenTerminal(options)) {
            Some(WindowReply::Opened(result)) => result,
            _ => Err(no_answer()),
        }
    }

    fn send_text(&mut self, terminal: u64, text: String) -> Result<(), String> {
        self.host.require_terminal()?;
        self.host
            .window_done(WindowCall::SendText { terminal, text })
    }

    fn show(&mut self, terminal: u64, focus: bool) -> Result<(), String> {
        self.host.require_terminal()?;
        self.host
            .window_done(WindowCall::ShowTerminal { terminal, focus })
    }

    fn close(&mut self, terminal: u64) {
        if self.host.require_terminal().is_ok() {
            self.host.tell(WindowCall::CloseTerminal(terminal));
        }
    }
}

impl review::Host for State {
    fn propose(&mut self, proposal: review::Proposal) -> Result<u64, String> {
        self.host.require_project()?;
        let id = self.host.next_id();
        self.host
            .window_done(WindowCall::Propose { id, proposal })
            .map(|()| id)
    }

    fn withdraw(&mut self, proposal: u64) {
        self.host.tell(WindowCall::Withdraw(proposal));
    }
}

impl git::Host for State {
    fn repositories(&mut self) -> Vec<git::Repository> {
        if let Err(err) = self.host.require_project() {
            self.host.warn(&err);
            return Vec::new();
        }
        match self.host.window(WindowCall::Repositories) {
            Some(WindowReply::Repositories(repositories)) => repositories,
            _ => Vec::new(),
        }
    }

    fn status(&mut self) -> Vec<git::Change> {
        if let Err(err) = self.host.require_project() {
            self.host.warn(&err);
            return Vec::new();
        }
        match self.host.window(WindowCall::GitStatus) {
            Some(WindowReply::Changes(changes)) => changes,
            _ => Vec::new(),
        }
    }

    fn diff(&mut self, path: String) -> Result<String, String> {
        self.host.require_project()?;
        match self.host.window(WindowCall::GitDiff(path)) {
            Some(WindowReply::Text(result)) => result,
            _ => Err(no_answer()),
        }
    }

    fn branches(&mut self, root: String) -> Result<Vec<git::Branch>, String> {
        self.host.require_project()?;
        match self.host.window(WindowCall::GitBranches(root)) {
            Some(WindowReply::Branches(result)) => result,
            _ => Err(no_answer()),
        }
    }

    fn new_branch(&mut self, root: String, name: String, start: Option<String>) -> u64 {
        self.host.git_operation(|id| WindowCall::GitNewBranch {
            id,
            root,
            name,
            start,
            quiet: false,
        })
    }

    fn checkout(&mut self, root: String, branch: String) -> u64 {
        self.host.git_operation(|id| WindowCall::GitCheckout {
            id,
            root,
            branch,
            quiet: false,
        })
    }

    fn new_branch_quietly(&mut self, root: String, name: String, start: Option<String>) -> u64 {
        self.host.git_operation(|id| WindowCall::GitNewBranch {
            id,
            root,
            name,
            start,
            quiet: true,
        })
    }

    fn checkout_quietly(&mut self, root: String, branch: String) -> u64 {
        self.host.git_operation(|id| WindowCall::GitCheckout {
            id,
            root,
            branch,
            quiet: true,
        })
    }

    fn set_commit_template(&mut self, template: Option<git::CommitTemplate>) {
        if let Err(err) = self.host.require_project() {
            self.host.warn(&err);
            return;
        }
        self.host.tell(WindowCall::SetCommitTemplate(template));
    }
}

impl diagnostics::Host for State {
    fn get(&mut self, path: Option<String>) -> Vec<diagnostics::FileDiagnostics> {
        if let Err(err) = self.host.require_project() {
            self.host.warn(&err);
            return Vec::new();
        }
        match self.host.window(WindowCall::Diagnostics(path)) {
            Some(WindowReply::Diagnostics(files)) => files,
            _ => Vec::new(),
        }
    }

    fn publish(&mut self, path: String, diagnostics: Vec<diagnostics::Diagnostic>) {
        self.host
            .tell(WindowCall::PublishDiagnostics { path, diagnostics });
    }

    fn clear(&mut self) {
        self.host.tell(WindowCall::ClearDiagnostics);
    }
}

impl picker::Host for State {
    fn open(&mut self, mut spec: picker::PickerSpec) -> u64 {
        let id = self.host.next_id();
        spec.anchor = self.host.checked_anchor(spec.anchor);
        self.host.call(HostCall::OpenPicker { id, spec });
        id
    }

    fn update(&mut self, picker: u64, items: Vec<picker::PickerItem>, loading: bool) {
        self.host.call(HostCall::UpdatePicker {
            id: picker,
            items,
            loading,
        });
    }

    fn close(&mut self, picker: u64) {
        self.host.call(HostCall::ClosePicker { id: picker });
    }
}

impl links::Host for State {
    fn set_patterns(&mut self, patterns: Vec<links::LinkPattern>) -> Result<(), String> {
        self.host.window_done(WindowCall::SetLinkPatterns(patterns))
    }

    fn describe(&mut self, request: u64, markdown: Option<String>) {
        self.host
            .tell(WindowCall::DescribeLink { request, markdown });
    }
}

impl agent::Host for State {
    fn new_session(&mut self, spec: agent::SessionSpec) -> Result<String, String> {
        self.host.require_claude()?;
        match self.host.window(WindowCall::NewClaudeSession(spec)) {
            Some(WindowReply::Session(result)) => result,
            _ => Err(no_answer()),
        }
    }

    fn open_chats(&mut self) -> Vec<agent::OpenChat> {
        if let Err(err) = self.host.require_claude() {
            self.host.warn(&err);
            return Vec::new();
        }
        match self.host.window(WindowCall::OpenChats) {
            Some(WindowReply::Chats(chats)) => chats,
            _ => Vec::new(),
        }
    }

    fn add_to_draft(&mut self, chat: String, text: String) -> Result<(), String> {
        self.host.require_claude()?;
        self.host.window_done(WindowCall::AddToDraft { chat, text })
    }
}

impl contexts::Host for State {
    fn switch(
        &mut self,
        save: Option<contexts::ContextRef>,
        load: Option<String>,
    ) -> Result<(), String> {
        self.host.require_project()?;
        self.host
            .window_done(WindowCall::SwitchContext { save, load })
    }

    fn remove(&mut self, key: String) {
        if self.host.require_project().is_ok() {
            self.host.tell(WindowCall::RemoveContext(key));
        }
    }
}
