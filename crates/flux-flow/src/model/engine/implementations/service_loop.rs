//! The coordinator thread of [`FlowService`]: it sleeps on a `Condvar` until a command arrives
//! or the engine's next wake-up time, and hands the work to short-lived worker threads.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use crate::model::engine::{FlowEngine, ServiceCommand, ServiceMailbox};

/// Minimum sleep floor in [`FlowService`] when a wake tick launched zero runs to guarantee zero
/// busy-spin even under unusual clock/DST transitions.
const SERVICE_SPIN_FLOOR: Duration = Duration::from_secs(1);

fn wake_coordinator(mailbox: &Arc<(Mutex<ServiceMailbox>, Condvar)>) {
    let (lock, cv) = &**mailbox;
    let mut mb = lock.lock().unwrap_or_else(PoisonError::into_inner);
    if !mb.shutdown {
        mb.queue.push_back(ServiceCommand::Tick);
        cv.notify_one();
    }
}

pub fn service_loop(engine: Arc<FlowEngine>, mailbox: Arc<(Mutex<ServiceMailbox>, Condvar)>) {
    let (lock, cv) = &*mailbox;
    let mut last_empty_tick = false;

    loop {
        let cmd = {
            let mut mb = lock.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                if mb.shutdown {
                    return;
                }
                if let Some(cmd) = mb.queue.pop_front() {
                    last_empty_tick = false;
                    break Some(cmd);
                }
                match engine.next_wake_at() {
                    None => {
                        last_empty_tick = false;
                        // Zero idle CPU: sleep indefinitely until a command wakes us.
                        mb = cv.wait(mb).unwrap_or_else(PoisonError::into_inner);
                    }
                    Some(wake_unix) => {
                        let now = engine.host.clock.now_unix_secs();
                        let wait = if wake_unix <= now {
                            if !last_empty_tick {
                                break None;
                            }
                            // Defensive floor: never busy-spin even if a wake timestamp remained
                            // at-or-before `now`.
                            SERVICE_SPIN_FLOOR
                        } else {
                            Duration::from_secs(wake_unix.saturating_sub(now))
                        };
                        let (guard, result) = cv
                            .wait_timeout(mb, wait)
                            .unwrap_or_else(PoisonError::into_inner);
                        mb = guard;
                        if result.timed_out() {
                            break None;
                        }
                    }
                }
            }
        };

        match cmd {
            Some(ServiceCommand::Ingest(event)) => {
                let engine_worker = Arc::clone(&engine);
                let mailbox_worker = Arc::clone(&mailbox);
                let _ = thread::Builder::new()
                    .name("flux-flow-run".into())
                    .spawn(move || {
                        engine_worker.ingest_event(event);
                        wake_coordinator(&mailbox_worker);
                    });
            }
            Some(ServiceCommand::DigestRateLimited(event)) => {
                let engine_worker = Arc::clone(&engine);
                let _ = thread::Builder::new()
                    .name("flux-flow-ratelimit".into())
                    .spawn(move || {
                        engine_worker.digest_rate_limited_event(event);
                    });
            }
            Some(ServiceCommand::ResolveApproval {
                approval_id,
                resolution,
            }) => {
                let engine_worker = Arc::clone(&engine);
                let mailbox_worker = Arc::clone(&mailbox);
                let _ = thread::Builder::new()
                    .name("flux-flow-resume".into())
                    .spawn(move || {
                        let _ = engine_worker.resolve_approval(&approval_id, resolution);
                        wake_coordinator(&mailbox_worker);
                    });
            }
            Some(ServiceCommand::ProcessDigest(digest_id)) => {
                let engine_worker = Arc::clone(&engine);
                let mailbox_worker = Arc::clone(&mailbox);
                let _ = thread::Builder::new()
                    .name("flux-flow-digest".into())
                    .spawn(move || {
                        let _ = engine_worker.process_digest_entry(&digest_id);
                        wake_coordinator(&mailbox_worker);
                    });
            }
            Some(ServiceCommand::RunQueuedNow {
                flow_id,
                coalesce_key,
            }) => {
                let engine_worker = Arc::clone(&engine);
                let mailbox_worker = Arc::clone(&mailbox);
                let _ = thread::Builder::new()
                    .name("flux-flow-run-now".into())
                    .spawn(move || {
                        if let Err(err) = engine_worker.run_queued_now(&flow_id, &coalesce_key) {
                            log::warn!("Run queued item now failed: {err}");
                        }
                        wake_coordinator(&mailbox_worker);
                    });
            }
            Some(ServiceCommand::SetKillSwitch(active)) => {
                // Execute synchronously on the coordinator thread so rapid Stop/Resume toggles
                // always apply in strict FIFO order without racing across worker threads.
                engine.set_kill_switch(active);
            }
            Some(ServiceCommand::DryRun {
                flow_id,
                event,
                options,
                reply,
            }) => {
                let engine_worker = Arc::clone(&engine);
                let _ = thread::Builder::new()
                    .name("flux-flow-dry".into())
                    .spawn(move || {
                        let report = engine_worker.dry_run_with_options(&flow_id, event, options);
                        let _ = reply.send(report);
                    });
            }
            Some(ServiceCommand::Tick) | None => {
                // Fast, non-blocking maintenance on the coordinator; drained runs execute on
                // worker threads so the coordinator (and FlowService::drop) never blocks on agents!
                engine.reap_idle_sessions();
                engine.sweep_expired_approvals();
                engine.sweep_expired_queue();
                let due_timers = engine.pop_due_timer_events();
                let launched_timer = !due_timers.is_empty();
                for (flow, trigger_node_id, trigger_cfg, event) in due_timers {
                    let engine_worker = Arc::clone(&engine);
                    let mailbox_worker = Arc::clone(&mailbox);
                    let _ =
                        thread::Builder::new()
                            .name("flux-flow-timer".into())
                            .spawn(move || {
                                engine_worker.run_timer_event(
                                    flow,
                                    trigger_node_id,
                                    trigger_cfg,
                                    event,
                                );
                                wake_coordinator(&mailbox_worker);
                            });
                }
                if let Some((item, flow, trigger_cfg)) = engine.pop_next_drainable() {
                    last_empty_tick = false;
                    let engine_worker = Arc::clone(&engine);
                    let mailbox_worker = Arc::clone(&mailbox);
                    let _ =
                        thread::Builder::new()
                            .name("flux-flow-drain".into())
                            .spawn(move || {
                                engine_worker.run_drained_item(item, flow, trigger_cfg);
                                wake_coordinator(&mailbox_worker);
                            });
                } else {
                    last_empty_tick = !launched_timer;
                }
            }
        }
    }
}
