use std::time::{Duration, Instant};

use flux_dap::{AdapterRegistry, DebugRequest};
use gpui::{App, AsyncWindowContext, Task};

use crate::agents::tools::{MAX_TEST_TIMEOUT_SECONDS, MAX_WAIT_SECONDS, TEST_TIMEOUT_SECONDS};
use crate::base::contributions;
use crate::debug::for_agents::debug_error;
use crate::run::api::{RunRequest, StartedBy, StoppedBy};
use crate::workspace::run_tools::{Call, LaunchPlan, Occupant, Watched};
use crate::workspace::{Workspace, debug_tools};

const CHANGED: &str = "What was approved has changed since: the configuration, or what has to stop \
    for it. Nothing ran. Look at run_list_configs and ask again.";

/// What runs is given this long to end before something else takes its place.
const TO_END: Duration = Duration::from_secs(5);

impl Call {
    /// Starts a run or a debugging, once the user has approved it. After their answer everything is
    /// read anew: only what they saw starts.
    pub(super) async fn launch(&self, cx: &mut AsyncWindowContext) -> Result<String, String> {
        let debugs = self.tool.starts_with("debug_");
        if debugs {
            debug_tools::wait_for_own_control(self, cx).await?;
        }
        let approved = self.plan(cx).await?;
        self.approve(approved.card(), cx).await?;
        let end = self.deadline(match self.tool.as_str() {
            "run_execute" => 10,
            _ => MAX_WAIT_SECONDS,
        });
        let saving = self.update(cx, |workspace, _, cx| {
            self.check_chat(workspace, cx)?;
            Ok(workspace.save_project_files(cx))
        })?;
        saving.await;
        let now = self.plan(cx).await?;
        if !now.is_what_was(&approved) {
            return Err(CHANGED.into());
        }
        match debugs {
            true => self.start_debugging(now, end, cx).await,
            false => self.start_run(now, end, cx).await,
        }
    }

    async fn plan(&self, cx: &mut AsyncWindowContext) -> Result<LaunchPlan, String> {
        let mut request = self.target(cx).await?;
        request.by = StartedBy::Agent(self.caller);
        let plugins = self.update(cx, |_, _, cx| Ok(contributions::debug_adapters(cx)))?;
        let (root, tool) = (self.root.clone(), self.tool.clone());
        let planning = cx.background_executor().spawn(async move {
            let own = AdapterRegistry::default().with(plugins);
            let registry = match own.clone().with_project(&root) {
                Ok(registry) => registry,
                Err(error) if tool.starts_with("debug_") => {
                    return Err(debug_error(&error));
                }
                Err(_) => own,
            };
            LaunchPlan::new(&tool, request, &root, registry)
        });
        let mut plan = planning.await?;
        plan.stops = self.update(cx, |workspace, _, cx| {
            Ok(self.occupant(&plan.request, workspace, cx))
        })?;
        Ok(plan)
    }

    /// What somebody else runs or debugs in the place of `request`; the agent's own goes without a
    /// question, unless the user has taken it over.
    fn occupant(&self, request: &RunRequest, workspace: &Workspace, cx: &App) -> Option<Occupant> {
        let words = |name: &str, agent, number| Occupant {
            number,
            words: format!("{name} ({}, #{number})", self.owner(agent)),
        };
        if self.tool.starts_with("debug_") {
            let debugger = workspace.debug.debugger.read(cx);
            let session = debugger.session().filter(|session| !session.is_over())?;
            let own = session.agent() == Some(self.caller) && !session.is_taken();
            return (!own).then(|| words(session.title(), session.agent(), session.number()));
        }
        let run = workspace.run.panel.read(cx).tabs().going(request)?;
        let agent = run.request.by.agent();
        let own = agent == Some(self.caller);
        (!own).then(|| words(&run.request.config.name, agent, run.serial))
    }

    async fn start_debugging(
        &self,
        plan: LaunchPlan,
        end: Instant,
        cx: &mut AsyncWindowContext,
    ) -> Result<String, String> {
        let number = self.update(cx, |workspace, _, cx| {
            self.check_chat(workspace, cx)?;
            if !plan.lets_stop(self.occupant(&plan.request, workspace, cx).as_ref()) {
                return Err(CHANGED.into());
            }
            let request = DebugRequest {
                root: self.root.clone(),
                config: plan.request.config,
                tests: plan.request.asked.into_iter().collect(),
            };
            let started = workspace.debug.debugger.update(cx, |debugger, cx| {
                debugger.start_for_agent(request, self.caller, plan.registry, cx)
            });
            started.ok_or_else(|| "The debugging didn't start. Try once more.".into())
        })?;
        debug_tools::next_stop(self, number, None, end, cx).await
    }

    async fn start_run(
        &self,
        plan: LaunchPlan,
        end: Instant,
        cx: &mut AsyncWindowContext,
    ) -> Result<String, String> {
        let request = &plan.request;
        self.update(cx, |workspace, _, cx| {
            self.check_chat(workspace, cx)?;
            if !plan.lets_stop(self.occupant(request, workspace, cx).as_ref()) {
                return Err(CHANGED.into());
            }
            workspace.run.panel.update(cx, |panel, cx| {
                if let Some(serial) = panel.tabs().going(request).map(|run| run.serial) {
                    panel.stop_by(serial, StoppedBy::Agent, cx);
                }
            });
            Ok(())
        })?;
        self.until(
            Watched::Runs,
            Instant::now() + TO_END,
            cx,
            |workspace, late, cx| {
                let still = workspace.run.panel.read(cx).tabs().going(request).is_some();
                match (still, late) {
                    (false, _) => Ok(Some(())),
                    (true, false) => Ok(None),
                    (true, true) => Err(
                        "The run before it is still stopping. Try once more in a few seconds."
                            .into(),
                    ),
                }
            },
        )
        .await?;
        let serial = self.update(cx, |workspace, window, cx| {
            self.check_chat(workspace, cx)?;
            workspace.run.panel.update(cx, |panel, cx| {
                panel.start(request.clone(), Task::ready(()), window, cx);
                let run = panel.tabs().going(request);
                let serial = run.ok_or("The run didn't start. Try once more.")?.serial;
                if self.tool == "test_run" {
                    let given = self.input["timeout_seconds"].as_u64();
                    let seconds = given.unwrap_or(TEST_TIMEOUT_SECONDS);
                    let seconds = seconds.clamp(1, MAX_TEST_TIMEOUT_SECONDS);
                    panel.limit(serial, Duration::from_secs(seconds), cx);
                }
                Ok(serial)
            })
        })?;
        self.follow(serial, end, cx).await
    }
}
