use std::time::{Duration, Instant};

use flux_run::RunState;
use gpui::AsyncWindowContext;

use crate::agents::tools::{AnswerPage, MAX_ANSWER_BYTES};
use crate::run::RunTab;
use crate::run::api::StoppedBy;
use crate::run::for_agents::{failures, output_of, summary};
use crate::workspace::run_tools::{Call, Watched};

/// A run that was asked to end is waited for this long.
const TO_END: Duration = Duration::from_secs(5);

/// The rest of an answer is for its head and what the last failure is longer by.
const ROOM_FOR_FAILURES: usize = MAX_ANSWER_BYTES * 3 / 4;

/// The words when a run isn't there any more.
pub(super) fn no_run(serial: u64) -> String {
    format!(
        "There is no run {serial}: its tab was closed, or the same was started again. \
         run_list_configs has the runs there are."
    )
}

impl Call {
    /// The answer of what has started a run: when it has ended, or `end` has come.
    pub(super) async fn follow(
        &self,
        serial: u64,
        end: Instant,
        cx: &mut AsyncWindowContext,
    ) -> Result<String, String> {
        let root = self.root.clone();
        let writing = self
            .until(Watched::Runs, end, cx, |workspace, late, cx| {
                let run = workspace.run.panel.read(cx).tabs().run(serial);
                let run = run.ok_or_else(|| no_run(serial))?;
                if run.is_active() && !late {
                    return Ok(None);
                }
                let failed: Vec<_> = (run.tests.iter())
                    .flat_map(|tests| tests.failed().into_iter().map(|test| tests.failure(&test)))
                    .collect();
                let head = summary(run);
                let goes_on = run.is_active();
                let passed = matches!(run.state, RunState::Exited { code: Some(0) });
                // The results are enough, unless there are none: the build failed.
                let results_only = run.tests.is_some() && (passed || !failed.is_empty());
                let printed = match results_only {
                    true => None,
                    false => Some(output_of(run, None)?),
                };
                let root = root.clone();
                Ok(Some(cx.background_executor().spawn(async move {
                    match printed {
                        Some(printed) => AnswerPage {
                            head: &head,
                            text: &printed.text,
                            gone: printed.gone,
                            offset: None,
                            goes_on,
                        }
                        .write(),
                        None => {
                            format!("{head}\n\n{}", failures(&failed, &root, ROOM_FOR_FAILURES))
                        }
                    }
                })))
            })
            .await?;
        Ok(writing.await)
    }

    /// `run_get_output`: with `wait_seconds` it waits for more than there was, or for the end.
    pub(super) async fn read_output(&self, cx: &mut AsyncWindowContext) -> Result<String, String> {
        let serial = self.input["run_id"]
            .as_u64()
            .ok_or("Supply run_id: run_list_configs has them.")?;
        let test = self.input["test"].as_str();
        let end = self.deadline(0);
        let mut known = None;
        let watched = Watched::Output(serial);
        self.until(watched, end, cx, |workspace, late, cx| {
            let run = workspace.run.panel.read(cx).tabs().run(serial);
            let run = run.ok_or_else(|| no_run(serial))?;
            let so_far = written(run);
            let is_first = known.is_none();
            let more = *known.get_or_insert(so_far) != so_far;
            if run.is_active() && !late && !more && !is_first {
                return Ok(None);
            }
            let printed = output_of(run, test)?;
            let unread = |offset| offset < printed.gone + printed.text.len();
            if run.is_active() && !late && !more && !self.offset().is_some_and(unread) {
                return Ok(None);
            }
            let owner = run.request.by.agent();
            let head = match owner == Some(self.caller) {
                true => summary(run),
                false => format!("started_by: {}\n{}", self.owner(owner), summary(run)),
            };
            let page = AnswerPage {
                head: &head,
                text: &printed.text,
                gone: printed.gone,
                offset: self.offset(),
                goes_on: run.is_active(),
            };
            Ok(Some(page.write()))
        })
        .await
    }

    /// `run_stop`: only the agent's own.
    pub(super) async fn stop_run(&self, cx: &mut AsyncWindowContext) -> Result<String, String> {
        let serial = self.input["run_id"]
            .as_u64()
            .ok_or("Supply run_id: run_list_configs has them.")?;
        self.update(cx, |workspace, _, cx| {
            let run = workspace.run.panel.read(cx).tabs().run(serial);
            let agent = run.ok_or_else(|| no_run(serial))?.request.by.agent();
            if agent != Some(self.caller) {
                return Err(format!(
                    "Run {serial} was started by {}: only your own can be stopped. Ask the user \
                     if it is in the way.",
                    self.owner(agent)
                ));
            }
            workspace
                .run
                .panel
                .update(cx, |panel, cx| panel.stop_by(serial, StoppedBy::Agent, cx));
            Ok(())
        })?;
        let end = Instant::now() + TO_END;
        self.until(Watched::Runs, end, cx, |workspace, late, cx| {
            let run = workspace.run.panel.read(cx).tabs().run(serial);
            let run = run.ok_or_else(|| no_run(serial))?;
            Ok((late || !run.is_active()).then(|| summary(run)))
        })
        .await
    }
}

/// How much a run has written so far: only to notice that there is more.
fn written(run: &RunTab) -> usize {
    match &run.tests {
        Some(tests) => tests.output().end(),
        None => run.output.end(),
    }
}
