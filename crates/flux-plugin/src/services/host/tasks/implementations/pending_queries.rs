//! The queries and runs waiting for their answers, and how long they wait.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::api::tasks::Task;
use crate::runtime::{EventSender, InstanceRole};
use crate::services::host::tasks::{Pending, PendingRun, sources};

/// How long `run` waits for the source's `started`; `FLUX_TASK_RUN_TIMEOUT_MS` makes it shorter
/// for a check (a source that doesn't answer).
const RUN_TIMEOUT: Duration = Duration::from_secs(60);

/// The queries waiting for answers, by id.
pub(in crate::services::host::tasks) fn queries() -> &'static Mutex<HashMap<u64, Pending>> {
    static QUERIES: OnceLock<Mutex<HashMap<u64, Pending>>> = OnceLock::new();
    QUERIES.get_or_init(Default::default)
}

/// A source's answer: its plugin and the tasks it gave, or why it couldn't.
pub(in crate::services::host::tasks) type Answer = (Arc<str>, Result<Vec<Task>, String>);

/// The runs waiting for the source's `started`, by id.
pub(in crate::services::host::tasks) fn runs() -> &'static Mutex<HashMap<u64, PendingRun>> {
    static RUNS: OnceLock<Mutex<HashMap<u64, PendingRun>>> = OnceLock::new();
    RUNS.get_or_init(Default::default)
}

pub(in crate::services::host::tasks) static TOKENS: AtomicU64 = AtomicU64::new(1);

/// The ids of the queries and the runs: one counter, so `respond` and `started` never mix them.
pub(in crate::services::host::tasks) static IDS: AtomicU64 = AtomicU64::new(1);

/// The instance that answers for each source plugin, by plugin id: the service, else the window
/// with the smallest id — never the asking instance (its token).
pub(in crate::services::host::tasks) fn answering(
    asker: Option<u64>,
) -> BTreeMap<Arc<str>, EventSender> {
    let mut chosen: BTreeMap<Arc<str>, (u8, u64, EventSender)> = BTreeMap::new();
    for source in sources().0.lock().unwrap().iter() {
        if Some(source.token) == asker {
            continue;
        }
        let rank = match source.role {
            InstanceRole::Service => (0, 0),
            InstanceRole::Window(window) => (1, window),
        };
        let better = chosen
            .get(&source.plugin)
            .is_none_or(|(kind, window, _)| rank < (*kind, *window));
        if better {
            chosen.insert(
                source.plugin.clone(),
                (rank.0, rank.1, source.events.clone()),
            );
        }
    }
    chosen
        .into_iter()
        .map(|(plugin, (_, _, events))| (plugin, events))
        .collect()
}

/// How long a run of `plugin`'s waits for its `started`.
pub(in crate::services::host::tasks) fn run_timeout(plugin: &str) -> Duration {
    #[cfg(test)]
    if let Some(timeout) = test_run_timeouts().lock().unwrap().get(plugin) {
        return *timeout;
    }
    let _ = plugin;
    std::env::var("FLUX_TASK_RUN_TIMEOUT_MS")
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map_or(RUN_TIMEOUT, Duration::from_millis)
}

/// Tests: a shorter wait for a source's `started`, by the source's plugin id.
#[cfg(test)]
pub(crate) fn test_run_timeouts() -> &'static Mutex<HashMap<String, Duration>> {
    static TIMEOUTS: OnceLock<Mutex<HashMap<String, Duration>>> = OnceLock::new();
    TIMEOUTS.get_or_init(Default::default)
}

/// "a minute", "5 seconds", "500 ms": how long a wait was, for an error.
pub(in crate::services::host::tasks) fn spoken(wait: Duration) -> String {
    match wait.as_secs() {
        0 => format!("{} ms", wait.as_millis()),
        1 => "a second".into(),
        60 => "a minute".into(),
        seconds => format!("{seconds} seconds"),
    }
}
