//! What an agent runs, asks about and debugs, shown without an agent, for the steps of the UI
//! scenarios (the `scenario` feature).

use gpui::{App, Context, Entity, EntityId, Window};

use super::Workspace;
use crate::agents::api::{LiveRun, ToolApproval};
use crate::agents::session::AgentSession;
use crate::run::api::{RunRequest, StartedBy};
use flux_dap::DebugRequest;

impl Workspace {
    /// The `number`-th live session, from 1 in the order they were opened.
    pub(crate) fn scenario_session(&self, number: usize, cx: &App) -> Option<Entity<AgentSession>> {
        let sessions = self.claude.read(cx).sessions();
        sessions.get(number.checked_sub(1)?).cloned()
    }

    /// `runs` is all that the agent of `session` runs; what the others run stays.
    pub(crate) fn scenario_live_runs(
        &mut self,
        session: EntityId,
        runs: Vec<LiveRun>,
        cx: &mut Context<Self>,
    ) {
        self.claude.update(cx, |store, cx| {
            let others = store.sessions().iter().map(Entity::entity_id);
            let mut all: Vec<(EntityId, LiveRun)> = others
                .filter(|other| *other != session)
                .flat_map(|other| {
                    let runs = store.live_runs(other).iter().cloned();
                    runs.map(move |run| (other, run))
                })
                .collect();
            all.extend(runs.into_iter().map(|run| (session, run)));
            store.set_live_runs(all, cx);
        });
    }

    /// The agent asks to run `approval`; the user's word is printed once it comes.
    pub(crate) fn scenario_ask(
        &mut self,
        session: &Entity<AgentSession>,
        request: String,
        approval: ToolApproval,
        cx: &mut Context<Self>,
    ) {
        let answer = session.update(cx, |session, cx| {
            session.approve_tool(&request, approval, cx)
        });
        cx.spawn(async move |_, _| match answer.await {
            Ok(Ok(())) => println!("AGENT-ANSWER {request} -> allowed"),
            Ok(Err(refusal)) => println!("AGENT-ANSWER {request} -> {}", refusal.for_agent()),
            Err(_) => println!("AGENT-ANSWER {request} -> none"),
        })
        .detach();
    }

    /// The agent that debugs evaluates `expression`; the answer goes to the console as well.
    pub(crate) fn scenario_evaluate(&mut self, expression: &str, cx: &mut Context<Self>) {
        self.debug
            .debugger
            .update(cx, |debugger, cx| debugger.evaluate(expression, cx));
    }

    /// Runs (`debugs` — debugs) the configuration called `name` as the agent of `session` would.
    pub(crate) fn scenario_start(
        &mut self,
        session: EntityId,
        name: &str,
        debugs: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<()> {
        let mut configs = self.run.toolbar.configs.iter();
        let config = configs.find(|config| config.name == name)?.clone();
        let by = StartedBy::Agent(session);
        if !debugs {
            let request = RunRequest {
                by,
                ..RunRequest::configuration(config)
            };
            self.run_request(request, window, cx);
            return Some(());
        }
        let request = DebugRequest {
            root: self.root.clone()?,
            config,
            tests: Vec::new(),
        };
        self.start_debugging(request, by, cx);
        Some(())
    }
}
