//! The test runs: one at a time for a flow, nothing goes outside.

use std::time::{SystemTime, UNIX_EPOCH};

use flux_flow::{DryRunOptions, FlowId};
use gpui::{AppContext as _, Context};

use crate::model::service::FlowsModel;
use crate::templates::synthetic_event_for_flow;
use flux_base::i18n::tr;

impl FlowsModel {
    pub fn is_dry_run_busy(&self, flow_id: &FlowId) -> bool {
        self.dry_run_busy.contains_key(flow_id)
    }

    pub fn run_dry_run(&mut self, flow_id: FlowId, sample_text: String, cx: &mut Context<Self>) {
        let Some(service) = &self.service else {
            return;
        };
        let Some(flow) = self
            .snapshot
            .flows
            .iter()
            .find(|f| f.id == flow_id)
            .cloned()
        else {
            return;
        };
        if self.dry_run_busy.contains_key(&flow_id) {
            return;
        }
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let event = synthetic_event_for_flow(&flow, &sample_text, now_unix);
        let (tx, rx) = std::sync::mpsc::channel();
        service.post_dry_run(flow_id.clone(), event, DryRunOptions::default(), tx);

        let wait = cx.background_spawn(async move { rx.recv().ok() });
        let going = flow_id.clone();
        let task = cx.spawn(async move |this, cx| {
            let outcome = wait.await;
            let _ = this.update(cx, |this, cx| {
                // Its own task: it ends here, so it may go.
                this.dry_run_busy.remove(&flow_id);
                match outcome {
                    Some(Ok(report)) => {
                        this.last_error = None;
                        this.dry_runs.insert(flow_id, report);
                    }
                    Some(Err(err)) => {
                        this.last_error = Some(err);
                    }
                    None => {
                        this.last_error = Some(tr("Dry run aborted.").to_string());
                    }
                }
                cx.notify();
            });
        });
        self.dry_run_busy.insert(going, task);
        cx.notify();
    }

    /// Lets go of a test run: its path leaves the canvas and its answer is dropped. A test run
    /// changes nothing outside Flux, so there is nothing to undo.
    pub fn stop_dry_run(&mut self, flow_id: &FlowId, cx: &mut Context<Self>) {
        if self.dry_run_busy.remove(flow_id).is_none() {
            return;
        }
        if self
            .live_traces
            .get(flow_id)
            .is_some_and(|trace| trace.dry_run)
        {
            self.live_traces.remove(flow_id);
        }
        cx.notify();
    }
}
