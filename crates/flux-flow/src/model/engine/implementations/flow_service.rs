use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use crate::event::{ApprovalResolution, DryRunOptions, DryRunReport, TriggerEvent};
use crate::model::FlowId;
use crate::model::engine::{FlowEngine, FlowService, ServiceCommand, ServiceMailbox, service_loop};

impl FlowService {
    pub fn start(engine: Arc<FlowEngine>) -> Result<Self, String> {
        let mailbox = Arc::new((
            Mutex::new(ServiceMailbox {
                queue: VecDeque::new(),
                shutdown: false,
            }),
            Condvar::new(),
        ));

        // Register wake hook so set_kill_switch(false), save_flow, set_flow_enabled, and run
        // completions automatically wake the sleeping coordinator.
        let wake_mailbox = Arc::clone(&mailbox);
        engine.set_wake_hook(Some(Arc::new(move || {
            let (lock, cv) = &*wake_mailbox;
            let mut mb = lock.lock().unwrap_or_else(PoisonError::into_inner);
            if !mb.shutdown {
                mb.queue.push_back(ServiceCommand::Tick);
                cv.notify_one();
            }
        })));

        let engine_bg = Arc::clone(&engine);
        let mailbox_bg = Arc::clone(&mailbox);

        let thread = thread::Builder::new()
            .name("flux-flow".into())
            .spawn(move || service_loop(engine_bg, mailbox_bg))
            .map_err(|err| format!("failed to spawn flux-flow thread: {err}"))?;

        Ok(Self {
            engine,
            mailbox,
            thread: Some(thread),
        })
    }

    pub fn engine(&self) -> &Arc<FlowEngine> {
        &self.engine
    }

    /// Posts a trigger event to the background engine without blocking the UI thread.
    pub fn post_event(&self, event: TriggerEvent) {
        self.push_command(ServiceCommand::Ingest(event));
    }

    /// Posts a rate-limited trigger event to the background engine so it is recorded in the digest.
    pub fn post_rate_limited_event(&self, event: TriggerEvent) {
        self.push_command(ServiceCommand::DigestRateLimited(event));
    }

    /// Posts an approval resolution to the background engine without blocking the UI thread.
    pub fn post_approval_resolution(&self, approval_id: String, resolution: ApprovalResolution) {
        self.push_command(ServiceCommand::ResolveApproval {
            approval_id,
            resolution,
        });
    }

    /// Posts manual digest processing ("Process" / "Разобрать") without blocking the caller.
    pub fn post_process_digest(&self, digest_id: String) {
        self.push_command(ServiceCommand::ProcessDigest(digest_id));
    }

    /// Posts «Выполнить сейчас» for a paused-queue item without blocking the caller.
    pub fn post_run_queued_now(&self, flow_id: FlowId, coalesce_key: String) {
        self.push_command(ServiceCommand::RunQueuedNow {
            flow_id,
            coalesce_key,
        });
    }

    /// Posts a global kill-switch toggle without blocking the caller.
    pub fn post_set_kill_switch(&self, active: bool) {
        self.push_command(ServiceCommand::SetKillSwitch(active));
    }

    /// Posts a dry-run on a worker thread and delivers its report via `reply`.
    pub fn post_dry_run(
        &self,
        flow_id: FlowId,
        event: TriggerEvent,
        options: DryRunOptions,
        reply: std::sync::mpsc::Sender<Result<DryRunReport, String>>,
    ) {
        self.push_command(ServiceCommand::DryRun {
            flow_id,
            event,
            options,
            reply,
        });
    }

    /// Wakes the background thread to re-evaluate the pause queue (e.g. after limits/region/power
    /// changed).
    pub fn wake(&self) {
        self.push_command(ServiceCommand::Tick);
    }

    fn push_command(&self, cmd: ServiceCommand) {
        let (lock, cv) = &*self.mailbox;
        let mut mb = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if !mb.shutdown {
            mb.queue.push_back(cmd);
            cv.notify_one();
        }
    }
}

impl Drop for FlowService {
    fn drop(&mut self) {
        self.engine.set_wake_hook(None);
        {
            let (lock, cv) = &*self.mailbox;
            let mut mb = lock.lock().unwrap_or_else(PoisonError::into_inner);
            mb.shutdown = true;
            cv.notify_all();
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}
