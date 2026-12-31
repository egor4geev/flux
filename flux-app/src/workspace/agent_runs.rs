//! What the agents run and debug in the window. The console shows it on a session's card and the
//! debug panel tells whose it is; their buttons act on the run panel and on the debugger.

use std::collections::HashMap;

use flux_agent::UserInput;
use flux_dap::DebugStatus;
use flux_run::RunState;
use gpui::{App, Context, EntityId, Window};

use super::Workspace;
use crate::agents::api::{LiveRun, LiveRunAction, LiveRunId, LiveRunState};
use crate::debug::api::AgentDriver;
use crate::i18n::tr;
use crate::run::RunTab;

impl Workspace {
    /// Tells the console and the debug panel what the agents run now.
    pub(super) fn publish_live_runs(&mut self, cx: &mut Context<Self>) {
        let runs = self.run.panel.read(cx).tabs().iter();
        let going = runs.filter(|tab| tab.is_active());
        let mut live: Vec<(EntityId, LiveRun)> = going
            .filter_map(|tab| Some((tab.request.by.agent()?, live_run(tab))))
            .collect();
        live.extend(self.live_debugging(cx));
        let chats = self.chats_of_runs(cx);
        self.run
            .panel
            .update(cx, |panel, cx| panel.set_chats(chats, cx));
        self.claude
            .update(cx, |store, cx| store.set_live_runs(live, cx));
        let driver = self.debug_driver(cx);
        self.debug
            .panel
            .update(cx, |panel, cx| panel.set_driver(driver, cx));
    }

    /// The titles of the chats whose agents have started the runs there are in the panel.
    fn chats_of_runs(&self, cx: &App) -> HashMap<EntityId, String> {
        let store = self.claude.read(cx);
        let runs = self.run.panel.read(cx).tabs().iter();
        runs.filter_map(|tab| tab.request.by.agent())
            .filter_map(|chat| Some((chat, store.session(chat)?.read(cx).title().to_string())))
            .collect()
    }

    fn live_debugging(&self, cx: &App) -> Option<(EntityId, LiveRun)> {
        let debugger = self.debug.debugger.read(cx);
        let session = debugger.session().filter(|_| debugger.is_live())?;
        let state = match session.status() {
            DebugStatus::Starting(_) => LiveRunState::Preparing,
            _ => LiveRunState::Debugging {
                place: session.stands_in().map(|place| {
                    let file = place.path.file_name().unwrap_or_default();
                    format!("{}:{}", file.to_string_lossy(), place.line + 1)
                }),
                taken: session.is_taken(),
            },
        };
        let run = LiveRun {
            id: LiveRunId::Debug(session.number()),
            title: session.title().to_string(),
            state,
        };
        Some((session.agent()?, run))
    }

    /// The agent whose debugging the panel shows; it stays there once it is over.
    fn debug_driver(&self, cx: &App) -> Option<AgentDriver> {
        let session = self.debug.debugger.read(cx).session()?;
        let chat = session.agent()?;
        let agent = self.claude.read(cx).session(chat)?;
        Some(AgentDriver {
            chat,
            title: agent.read(cx).title().to_string(),
            taken: session.is_taken(),
        })
    }

    /// A button of the strip in the console.
    pub(super) fn on_live_run(
        &mut self,
        run: LiveRunId,
        action: LiveRunAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (run, action) {
            (LiveRunId::Run(id), LiveRunAction::Open) => {
                self.run
                    .panel
                    .update(cx, |panel, cx| panel.activate(id, cx));
                self.show_run_panel(window, cx);
            }
            (LiveRunId::Run(id), LiveRunAction::Stop) => {
                self.run.panel.update(cx, |panel, cx| panel.stop(id, cx))
            }
            // Only a debugging is driven.
            (LiveRunId::Run(_), LiveRunAction::TakeOver | LiveRunAction::GiveBack) => {}
            (LiveRunId::Debug(number), action) => {
                // The strip may have been drawn for one that is over.
                let session = self.debug.debugger.read(cx).session();
                if session.is_some_and(|session| session.number() == number) {
                    self.on_live_debugging(action, window, cx);
                }
            }
        }
    }

    fn on_live_debugging(
        &mut self,
        action: LiveRunAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            LiveRunAction::Open => self.show_agent_debugging(window, cx),
            LiveRunAction::TakeOver => {
                self.take_over_debugging(cx);
                self.show_agent_debugging(window, cx);
            }
            LiveRunAction::GiveBack => self.give_back_debugging(cx),
            LiveRunAction::Stop => self
                .debug
                .debugger
                .update(cx, |debugger, cx| debugger.close(cx)),
        }
    }

    /// The panel, and the code when the program stands at a line of it. The keyboard stays in the
    /// console: the next key is for the strip's buttons, not for the file.
    fn show_agent_debugging(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_debug_panel(window, cx);
        self.go_to_execution(false, window, cx);
    }

    pub(super) fn take_over_debugging(&mut self, cx: &mut Context<Self>) {
        self.debug
            .debugger
            .update(cx, |debugger, cx| debugger.take_over(cx));
    }

    /// The agent goes on from where the program stands. One that has ended its turn meanwhile is
    /// told so in its chat, in sight of the user.
    pub(super) fn give_back_debugging(&mut self, cx: &mut Context<Self>) {
        let session = self.debug.debugger.read(cx).session();
        let Some(agent) = session.and_then(|session| session.agent()) else {
            return;
        };
        self.debug
            .debugger
            .update(cx, |debugger, cx| debugger.give_back(cx));
        let agent = self.claude.read(cx).session(agent).cloned();
        let Some(agent) = agent.filter(|agent| !agent.read(cx).model().is_working()) else {
            return;
        };
        let message = UserInput {
            text: tr("Debugging is yours again: go on from where the program stands.").into(),
            images: Vec::new(),
            priority: None,
        };
        agent.update(cx, |agent, cx| agent.send(message, cx));
    }
}

fn live_run(tab: &RunTab) -> LiveRun {
    let state = match (&tab.state, &tab.tests) {
        (RunState::Running, Some(tests)) => {
            let counts = tests.counts();
            LiveRunState::Testing {
                done: counts.passed + counts.failed + counts.skipped,
                of: tests.planned(),
                failed: counts.failed,
            }
        }
        (RunState::Running, None) => LiveRunState::Running,
        _ => LiveRunState::Preparing,
    };
    LiveRun {
        id: LiveRunId::Run(tab.id),
        title: tab.request.config.name.clone(),
        state,
    }
}
