use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::api::events::Event;
use crate::api::tasks::{Query, TaskQuery, TaskRun, TaskStarted};
use crate::host::HostState;
use crate::runtime::HostCall;
use crate::services::host::tasks::{IDS, PendingRun, instance_in, run_timeout, runs, spoken};

/// How long `run` waits for the project's window to be ready and the source's instance in it.
const WINDOW_TIMEOUT: Duration = Duration::from_secs(20);

impl HostState {
    /// `tasks.run` after the checks: the project's window, the source's instance there, its
    /// `started`.
    pub(in crate::services::host::tasks) fn run_action(
        &self,
        run: TaskRun,
        name: &str,
    ) -> Result<TaskStarted, String> {
        let deadline = Instant::now() + WINDOW_TIMEOUT;
        let (reply, answer) = mpsc::channel();
        self.call(HostCall::ProjectWindow {
            project: run.project.clone(),
            reply,
        });
        let window = match answer.recv_timeout(WINDOW_TIMEOUT) {
            Ok(window) => window?,
            Err(_) => return Err(format!("No window could open {}", run.project)),
        };
        let asker = self.task_source.as_ref().map(|source| source.token);
        let events = instance_in(&run.source, window, asker, deadline).unwrap_or_else(|| {
            Err(format!(
                "{name} didn't start in the window of {}",
                run.project
            ))
        })?;
        let id = IDS.fetch_add(1, Ordering::Relaxed);
        let (answer, received) = mpsc::channel();
        runs().lock().unwrap().insert(
            id,
            PendingRun {
                plugin: run.source.as_str().into(),
                answer,
            },
        );
        let timeout = run_timeout(&run.source);
        let sent = events.send(Event::TaskQuery(TaskQuery {
            id,
            query: Query::Run(run),
        }));
        let result = match sent {
            true => received.recv_timeout(timeout).ok(),
            false => None,
        };
        runs().lock().unwrap().remove(&id);
        result.unwrap_or_else(|| Err(format!("{name} didn't answer in {}", spoken(timeout))))
    }
}
