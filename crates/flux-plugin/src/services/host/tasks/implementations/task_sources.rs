//! The instances that answer for tasks, and finding the one of a plugin.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Instant;

use crate::runtime::{EventSender, InstanceRole};
use crate::services::host::tasks::{Source, SourceInstance, TOKENS};

/// The running instances of the source plugins, in the order they joined; the condition is
/// signalled when one joins (a `run` waits for the source's instance in a window just opened).
pub(in crate::services::host::tasks) fn sources() -> &'static (Mutex<Vec<SourceInstance>>, Condvar)
{
    static SOURCES: OnceLock<(Mutex<Vec<SourceInstance>>, Condvar)> = OnceLock::new();
    SOURCES.get_or_init(Default::default)
}

/// An instance of a plugin with `task-source = true` (`name` — the manifest's) joins the sources.
pub(crate) fn join(plugin: &str, name: &str, role: InstanceRole, events: &EventSender) -> Source {
    let token = TOKENS.fetch_add(1, Ordering::Relaxed);
    let (list, joined) = sources();
    list.lock().unwrap().push(SourceInstance {
        token,
        plugin: plugin.into(),
        name: name.into(),
        role,
        events: events.clone(),
    });
    joined.notify_all();
    Source { token }
}

/// The name of a running source plugin; none when it doesn't run (or gives no tasks).
pub(in crate::services::host::tasks) fn source_name(plugin: &str) -> Option<Arc<str>> {
    sources()
        .0
        .lock()
        .unwrap()
        .iter()
        .find(|source| *source.plugin == *plugin)
        .map(|source| source.name.clone())
}

/// The source's instance in a window, waiting for it to join until `deadline`: none when it
/// doesn't come. The asking instance (its token) can't answer while it waits: an error.
pub(in crate::services::host::tasks) fn instance_in(
    plugin: &str,
    window: u64,
    asker: Option<u64>,
    deadline: Instant,
) -> Option<Result<EventSender, String>> {
    let (list, joined) = sources();
    let mut list = list.lock().unwrap();
    loop {
        let found = list.iter().find(|source| {
            *source.plugin == *plugin && source.role == InstanceRole::Window(window)
        });
        if let Some(source) = found {
            if Some(source.token) == asker {
                return Some(Err(
                    "A plugin can't run its own action from the window that runs it: ask from \
                     its service"
                        .into(),
                ));
            }
            return Some(Ok(source.events.clone()));
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        list = joined.wait_timeout(list, left).unwrap().0;
    }
}
