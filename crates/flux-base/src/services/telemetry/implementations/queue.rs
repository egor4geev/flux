use super::{
    super::{Batch, Event},
    client, delivery, guard, storage,
};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;
const WEEK: u64 = 7 * 86400;
const MAX_BATCHES: usize = 96;
pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub(super) fn load(path: &Path, id: Uuid, url: &str) -> Vec<Batch> {
    let Some((old, mut batches)) = storage::read(path, 1024 * 1024)
        .and_then(|data| serde_json::from_slice::<(Uuid, Vec<Batch>)>(&data).ok())
    else {
        return vec![];
    };
    if old != id || batches.len() > MAX_BATCHES {
        return vec![];
    }
    batches.retain(|b| {
        storage::valid(b.batch_id)
            && b.events.len() <= 128
            && b.channel == Some(guard::channel())
            && b.local == url.starts_with("http://")
    });
    batches
}
pub(super) fn store(
    path: &Path,
    id: Uuid,
    url: &str,
    batches: &mut Vec<Batch>,
    events: &mut Vec<Event>,
) {
    for items in events.chunks(128) {
        batches.push(Batch {
            batch_id: Uuid::new_v4(),
            events: items.to_vec(),
            channel: Some(guard::channel()),
            local: url.starts_with("http://"),
        })
    }
    events.clear();
    let time = now();
    batches.retain(|b| {
        !b.events.is_empty() && b.events.iter().all(|e| e.at <= time && time - e.at < WEEK)
    });
    batches.drain(..batches.len().saturating_sub(MAX_BATCHES));
    save(path, id, batches)
}
fn save(path: &Path, id: Uuid, batches: &mut Vec<Batch>) {
    while let Ok(bytes) = serde_json::to_vec(&(id, &*batches)) {
        if bytes.len() <= 1024 * 1024 {
            storage::write(path, &bytes);
            break;
        }
        batches.remove(0);
    }
}
pub(super) fn deliver(
    path: &Path,
    id: Uuid,
    url: &str,
    batches: &mut Vec<Batch>,
    enabled: &AtomicBool,
    epoch: u64,
    closing: bool,
) {
    for _ in 0..if closing { 1 } else { 8 } {
        if !enabled.load(Ordering::Acquire) || !client::current(epoch) {
            break;
        }
        let Some(batch) = batches.first() else { break };
        let Some(json) = delivery::send(url, id, batch) else {
            break;
        };
        storage::sent(path, id, json);
        batches.remove(0);
        save(path, id, batches);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::Metric;
    #[test]
    fn stable_identity_and_bounded_buffer() -> anyhow::Result<()> {
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        std::fs::create_dir(&dir)?;
        let path = dir.join("usage-buffer.json");
        let id = Uuid::new_v4();
        std::fs::write(&path, serde_json::to_vec(&(id, vec![] as Vec<Event>))?)?;
        assert_eq!(storage::identity(&path), Some(id));
        std::fs::remove_file(&path)?;
        assert_eq!(storage::identity(&path), Some(id));
        let event = Event {
            at: now(),
            kind: Metric::TimeBoard,
            value: None,
            reason: None,
            provider: None,
            adapter: None,
        };
        let mut batches = vec![];
        let url = "http://localhost:80";
        store(
            &path,
            id,
            url,
            &mut batches,
            &mut vec![Event { at: 1, ..event }],
        );
        assert!(batches.is_empty());
        store(&path, id, url, &mut batches, &mut vec![event; 110 * 128]);
        let loaded = load(&path, id, url);
        assert_eq!(loaded.len(), MAX_BATCHES);
        assert!(loaded.iter().all(|b| b.events.len() == 128));
        assert!(load(&path, id, "https://example.org/v1/events").is_empty());
        assert!(std::fs::metadata(&path)?.len() <= 1024 * 1024);
        let fresh = Uuid::new_v4();
        assert!(storage::reset(&path, fresh));
        assert!(!path.exists());
        assert_eq!(storage::identity(&path), Some(fresh));
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
}
