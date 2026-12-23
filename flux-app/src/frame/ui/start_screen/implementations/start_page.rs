use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

use flux_agent::{AgentFactory, LimitStatus, ModeOption, ModeRole, SavedSession};
use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, Entity, EventEmitter, Focusable, ScrollHandle, SharedString, Window,
};

use crate::agents::{self, AgentStore};
use crate::base::agent_registry;
use crate::base::prompt_input::{PromptInput, PromptInputEvent};
use crate::base::region_guard;
use crate::frame::ui::start_screen::{
    AgentTask, ProjectRow, Sending, Shelf, StartPage, StartPageEvent, Stop,
};
use crate::i18n::{tr, trf};
use crate::project::{popup::head_branch, recent};

/// The histories of this many projects are read for «Continue», and this many chats of each.
const PROJECTS_READ: usize = 5;
const CHATS_READ: usize = 6;
/// The agents whose history is files. The others are asked through their program, started for each
/// project: too much for a list, so their chats come with the project's window.
const HISTORY_IN_FILES: &[&str] = &["claude"];

impl EventEmitter<StartPageEvent> for StartPage {}

impl StartPage {
    pub(crate) fn new(
        store: Entity<AgentStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field =
            cx.new(|cx| PromptInput::new(tr("Describe a task for the agent…"), cx).max_rows(8));
        let subscriptions = vec![
            cx.subscribe(&field, |this, _, event, cx| {
                if matches!(event, PromptInputEvent::Changed) {
                    this.sending.edited();
                    cx.notify();
                }
            }),
            cx.observe(&store, |this, _, cx| {
                this.rebuild_chats(cx);
                cx.notify();
            }),
            // Another window may have opened a project or finished a chat meanwhile.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.refresh(cx);
                }
            }),
        ];
        let bounds = || Rc::new(Cell::new(Bounds::default()));
        Self {
            store,
            others: Vec::new(),
            over_window: false,
            field,
            project: None,
            agent: None,
            modes: HashMap::new(),
            sending: Sending::default(),
            shelf: Shelf::default(),
            saved: Vec::new(),
            chats: Vec::new(),
            projects: Vec::new(),
            loaded: false,
            focus: cx.focus_handle(),
            stop: Stop::Field,
            row: 0,
            menu: None,
            chips: [bounds(), bounds(), bounds()],
            scroll: ScrollHandle::new(),
            reading: None,
            _subscriptions: subscriptions,
        }
    }

    /// The page came into sight: the lists are read again, the keyboard is in the field. `others` —
    /// the open projects of the other windows.
    pub(crate) fn shown(
        &mut self,
        others: Vec<(PathBuf, Entity<AgentStore>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.others = others;
        self.focus_field(window, cx);
        self.refresh(cx);
    }

    /// Whether there is a project or tabs under the page.
    pub(crate) fn set_over_window(&mut self, over_window: bool) {
        self.over_window = over_window;
    }

    pub(in crate::frame::ui::start_screen) fn focus_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop = Stop::Field;
        window.focus(&self.field.focus_handle(cx));
        cx.notify();
    }

    // --- The lists ---

    /// Reads the projects and the histories of those no window has, in the background.
    pub(in crate::frame::ui::start_screen) fn refresh(&mut self, cx: &mut Context<Self>) {
        let agents: Vec<_> = agent_registry::enabled_factories(cx)
            .into_iter()
            .filter(|agent| HISTORY_IN_FILES.contains(&agent.descriptor().id.as_str()))
            .map(|agent| {
                let settings = agent_registry::agent_settings(agent.descriptor().id.as_str(), cx);
                (agent, settings)
            })
            .collect();
        let open: Vec<PathBuf> = self
            .root(cx)
            .into_iter()
            .chain(self.others.iter().map(|(root, _)| root.clone()))
            .collect();
        let projects = cx.background_spawn(async move { read_projects() });
        let histories = move |projects: Vec<ProjectRow>| {
            let mut saved: Vec<(PathBuf, SavedSession)> = Vec::new();
            let closed = projects
                .iter()
                .filter(|project| !project.missing && !open.contains(&project.root));
            for project in closed.take(PROJECTS_READ) {
                for (agent, settings) in &agents {
                    // An agent that can't tell its history has none here.
                    let mut chats = agent
                        .list_sessions(settings, &project.root)
                        .unwrap_or_default();
                    chats.sort_by_key(|chat| std::cmp::Reverse(chat.modified));
                    chats.truncate(CHATS_READ);
                    saved.extend(chats.into_iter().map(|chat| (project.root.clone(), chat)));
                }
            }
            saved
        };
        self.reading = Some(cx.spawn(async move |this, cx| {
            let projects = projects.await;
            let known = projects.clone();
            // The projects don't wait for the chats.
            let shown = this.update(cx, |this, cx| {
                this.projects = projects;
                cx.notify();
            });
            if shown.is_err() {
                return;
            }
            let saved = cx
                .background_executor()
                .spawn(async move { histories(known) })
                .await;
            this.update(cx, |this, cx| {
                this.saved = saved;
                this.loaded = true;
                this.rebuild_chats(cx);
                cx.notify();
            })
            .ok();
        }));
        self.rebuild_chats(cx);
    }

    /// The rows of the list in sight.
    pub(in crate::frame::ui::start_screen) fn row_count(&self) -> usize {
        match self.shelf {
            Shelf::Chats => self.chats.len(),
            Shelf::Projects => self.projects.len(),
        }
    }

    pub(in crate::frame::ui::start_screen) fn show_shelf(
        &mut self,
        shelf: Shelf,
        cx: &mut Context<Self>,
    ) {
        self.shelf = shelf;
        self.row = 0;
        cx.notify();
    }

    // --- The task ---

    pub(in crate::frame::ui::start_screen) fn root(&self, cx: &App) -> Option<PathBuf> {
        self.store.read(cx).root().map(PathBuf::from)
    }

    /// The project the task goes to: the chosen one, else the window's, else the one opened last.
    pub(in crate::frame::ui::start_screen) fn task_project(&self, cx: &App) -> Option<PathBuf> {
        match &self.project {
            Some(chosen) => chosen.clone(),
            None => self.root(cx).or_else(|| {
                self.projects
                    .iter()
                    .filter(|project| !project.missing)
                    .max_by_key(|project| project.opened)
                    .map(|project| project.root.clone())
            }),
        }
    }

    /// The agent the task goes to: the chosen one, else the default one, else any — connected.
    pub(in crate::frame::ui::start_screen) fn task_agent(
        &self,
        cx: &App,
    ) -> Option<Arc<dyn AgentFactory>> {
        let ready = self.ready_agents(cx);
        let default = agent_registry::default_enabled_factory(cx)
            .map(|agent| agent.descriptor().id.as_str().to_string());
        self.agent
            .iter()
            .chain(&default)
            .find_map(|id| {
                ready
                    .iter()
                    .find(|agent| agent.descriptor().id.as_str() == id)
            })
            .or(ready.first())
            .cloned()
    }

    pub(in crate::frame::ui::start_screen) fn ready_agents(
        &self,
        cx: &App,
    ) -> Vec<Arc<dyn AgentFactory>> {
        let store = self.store.read(cx);
        agent_registry::enabled_factories(cx)
            .into_iter()
            .filter(|agent| store.is_agent_ready(agent.descriptor().id.as_str()))
            .collect()
    }

    /// The modes offered for `agent`: "Don't ask", which refuses what isn't allowed in advance,
    /// only when the settings start it so.
    pub(in crate::frame::ui::start_screen) fn agent_modes(
        &self,
        agent: &Arc<dyn AgentFactory>,
        cx: &App,
    ) -> Vec<ModeOption> {
        let id = agent.descriptor().id.as_str();
        let known = self
            .store
            .read(cx)
            .agent_state(id)
            .map(|state| state.modes.clone())
            .filter(|modes| !modes.is_empty())
            .unwrap_or_else(|| agent.default_modes());
        let current = agent_registry::agent_settings(id, cx).mode;
        known
            .into_iter()
            .filter(|mode| {
                mode.role != ModeRole::DontAsk || current.as_deref() == Some(mode.id.as_str())
            })
            .collect()
    }

    /// The mode of the task: chosen here, else the settings', else the asking one.
    pub(in crate::frame::ui::start_screen) fn task_mode(
        &self,
        agent: &Arc<dyn AgentFactory>,
        cx: &App,
    ) -> Option<ModeOption> {
        let id = agent.descriptor().id.as_str();
        let modes = self.agent_modes(agent, cx);
        let of = |id: Option<&String>| modes.iter().find(|mode| Some(&mode.id) == id);
        of(self.modes.get(id))
            .or(of(agent_registry::agent_settings(id, cx).mode.as_ref()))
            .or(modes.iter().find(|mode| mode.role == ModeRole::Default))
            .or(modes.first())
            .cloned()
    }

    pub(in crate::frame::ui::start_screen) fn can_send(&self, cx: &App) -> bool {
        self.sending != Sending::Going
            && !self.field.read(cx).text().trim().is_empty()
            && self.task_agent(cx).is_some()
    }

    /// ↵, the button: the task goes to its project, once. What is known to stop it — the country,
    /// a reached limit, a folder that is gone — is said here, and nothing is sent.
    pub(in crate::frame::ui::start_screen) fn send(&mut self, cx: &mut Context<Self>) {
        if !self.can_send(cx) {
            return;
        }
        let Some(agent) = self.task_agent(cx) else {
            return;
        };
        let project = self.task_project(cx);
        let gone = |root: &PathBuf| self.projects.iter().any(|p| p.missing && p.root == *root);
        let refused = if project.as_ref().is_some_and(gone) {
            Some(tr("Folder not found").into())
        } else {
            refusal(agent.as_ref(), cx)
        };
        if let Some(reason) = refused {
            return self.failed(reason, cx);
        }
        let task = AgentTask {
            text: self.field.read(cx).text(),
            project,
            mode: self.task_mode(&agent, cx).map(|mode| mode.id),
            agent: agent.descriptor().id.as_str().to_string(),
        };
        if self.sending.start() {
            cx.emit(StartPageEvent::Send(task));
            cx.notify();
        }
    }

    /// The task is in its chat: the card is empty for the next one.
    pub(crate) fn sent(&mut self, cx: &mut Context<Self>) {
        self.sending = Sending::Ready;
        self.field.update(cx, |field, cx| field.set_text("", cx));
        cx.notify();
    }

    /// The task didn't go: its text stays, `reason` shows under the card.
    pub(crate) fn failed(&mut self, reason: SharedString, cx: &mut Context<Self>) {
        self.sending = Sending::Failed(reason);
        cx.notify();
    }
}

/// Why the agent wouldn't take a task now, when that is known.
fn refusal(agent: &dyn AgentFactory, cx: &App) -> Option<SharedString> {
    let agent = agent.descriptor();
    let id = agent.id.as_str();
    if let Some(refusal) = region_guard::verdict_for(id, cx).refusal() {
        return Some(refusal.message_for(&agent.name).into());
    }
    let limits = agents::limits_for(id, cx)?;
    let now = SystemTime::now();
    // The window that is full says when it opens again; one that has reset since says nothing.
    let resets = [&limits.five_hour, &limits.seven_day]
        .into_iter()
        .flatten()
        .filter(|window| window.utilization >= 1. && window.resets_at > now)
        .map(|window| window.resets_at)
        .max()?;
    (limits.status == LimitStatus::Rejected).then(|| {
        trf(
            "{0} has reached its limit. It resets {1}.",
            &[&agent.name, &agents::resets_in(resets, now)],
        )
        .into()
    })
}

fn read_projects() -> Vec<ProjectRow> {
    recent::listed()
        .into_iter()
        .map(|(root, pinned, opened)| {
            let missing = !root.is_dir();
            ProjectRow {
                branch: if missing { None } else { head_branch(&root) },
                missing,
                pinned,
                opened,
                root,
            }
        })
        .collect()
}
