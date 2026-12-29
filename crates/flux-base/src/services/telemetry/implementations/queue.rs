use super::super::{Batch, Event};
use super::delivery;
use std::{
    fs,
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
pub(super) fn load(path: &Path) -> (Uuid, Vec<Batch>) {
    if let Ok(meta) = fs::metadata(path)
        && meta.len() <= 1024 * 1024
        && let Ok(data) = fs::read(path)
        && let Ok((id, batches)) = serde_json::from_slice::<(Uuid, Vec<Batch>)>(&data)
        && id.get_version_num() == 4
        && batches.len() <= MAX_BATCHES
        && batches
            .iter()
            .all(|b| b.batch_id.get_version_num() == 4 && b.events.len() <= 128)
    {
        return (id, batches);
    }
    (Uuid::new_v4(), vec![])
}
pub(super) fn flush(
    path: &Path,
    url: &str,
    id: Uuid,
    queue: &mut Vec<Batch>,
    events: &mut Vec<Event>,
    enabled: &AtomicBool,
    closing: bool,
) {
    for items in events.chunks(128) {
        queue.push(Batch {
            batch_id: Uuid::new_v4(),
            events: items.to_vec(),
        });
    }
    events.clear();
    let time = now();
    queue.retain(|b| {
        !b.events.is_empty() && b.events.iter().all(|e| e.at <= time && time - e.at < WEEK)
    });
    queue.drain(..queue.len().saturating_sub(MAX_BATCHES));
    save(path, id, queue);
    for _ in 0..if closing { 1 } else { 8 } {
        if !enabled.load(Ordering::Acquire) {
            break;
        }
        let Some(batch) = queue.first() else { break };
        if !delivery::send(url, id, batch) {
            break;
        }
        queue.remove(0);
    }
    save(path, id, queue);
}

fn save(path: &Path, id: Uuid, queue: &[Batch]) {
    let Ok(bytes) = serde_json::to_vec(&(id, queue)) else {
        return;
    };
    if bytes.len() > 1024 * 1024 {
        return;
    }
    let temp = path.with_extension("tmp");
    if fs::write(&temp, &bytes).is_ok() {
        let _ = fs::rename(temp, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::Metric;
    #[test]
    fn bounded_buffer_preserves_ids_and_removes_expired_data() {
        let path = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let id = Uuid::new_v4();
        let mut batches = vec![Batch {
            batch_id: Uuid::new_v4(),
            events: vec![Event {
                at: 1,
                kind: Metric::TimeBoard,
                value: None,
                provider: None,
                reason: None,
                adapter: None,
            }],
        }];
        flush(
            &path,
            "",
            id,
            &mut batches,
            &mut vec![],
            &AtomicBool::new(false),
            false,
        );
        assert!(batches.is_empty());
        let mut events = vec![
            Event {
                at: now(),
                kind: Metric::AgentChatgpt,
                value: None,
                provider: None,
                reason: None,
                adapter: None,
            };
            128 * 110
        ];
        flush(
            &path,
            "",
            id,
            &mut batches,
            &mut events,
            &AtomicBool::new(false),
            false,
        );
        let (loaded, stored) = load(&path);
        assert_eq!(loaded, id);
        assert_eq!(stored.len(), MAX_BATCHES);
        assert_eq!(stored[0].batch_id, batches[0].batch_id);
        assert!(fs::metadata(&path).unwrap().len() < 1024 * 1024);
        fs::remove_file(path).unwrap();
    }
}
