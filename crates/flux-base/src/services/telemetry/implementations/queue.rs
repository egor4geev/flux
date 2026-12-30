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
const MAX_BYTES: usize = 1024 * 1024;
pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
// Never forward arbitrary strings from the offline buffer.
fn valid_version(value: &str) -> bool {
    if value.len() > 32 {
        return false;
    }
    let Ok(v) = flux_update::Version::parse(value) else {
        return false;
    };
    [v.major, v.minor, v.patch]
        .into_iter()
        .all(|n| u32::try_from(n).is_ok())
        && v.build.is_empty()
        && (v.pre.is_empty()
            || v.pre.as_str().strip_prefix("beta.").is_some_and(|s| {
                s.split('.').count() <= 2 && s.split('.').all(|n| n.parse::<u32>().is_ok())
            }))
}

fn in_time(event: &Event, time: u64) -> bool {
    event.at <= time && time - event.at < WEEK
}

fn only_milestones(batch: &Batch) -> bool {
    batch.events.iter().all(|e| storage::milestone(e.kind))
}

/// Reads the buffer. Expired events stay in it until `store` sorts them out.
pub(super) fn load(path: &Path, id: Uuid, url: &str) -> Vec<Batch> {
    let Some((old, mut batches)) = storage::read(path, MAX_BYTES as u64)
        .and_then(|data| serde_json::from_slice::<(Uuid, Vec<Batch>)>(&data).ok())
    else {
        return vec![];
    };
    if old != id || batches.len() > MAX_BATCHES {
        return vec![];
    }
    batches.retain(|b| {
        storage::valid(b.batch_id)
            && !b.events.is_empty()
            && b.events.len() <= 128
            && b.channel.is_some()
            && b.app_version.as_deref().is_none_or(valid_version)
            && b.local == url.starts_with("http://")
    });
    batches
}
/// Drops what the buffer can't keep: expired counters and the oldest ones over its limits. A
/// milestone is reached once and has to live until its delivery, so it stays in its batch. The
/// batches with one go first: the receiver has to learn of the first launch no later than of the
/// counters after it, or it takes the install for an old one.
fn trim(id: Uuid, batches: &mut Vec<Batch>, time: u64) {
    for batch in batches.iter_mut() {
        let events = &mut batch.events;
        events.retain(|e| in_time(e, time) || storage::milestone(e.kind));
    }
    batches.retain(|b| !b.events.is_empty());
    while !fits(id, batches) {
        let Some(oldest) = batches.iter().position(|b| !only_milestones(b)) else {
            break;
        };
        let events = &mut batches[oldest].events;
        events.retain(|e| storage::milestone(e.kind));
        if events.is_empty() {
            batches.remove(oldest);
        }
    }
    batches.sort_by_key(|b| !b.events.iter().any(|e| storage::milestone(e.kind)));
    // The receiver takes no expired date: such a milestone gets the one of the oldest event left.
    let events = || batches.iter().flat_map(|b| &b.events);
    let oldest = events().filter(|e| in_time(e, time)).map(|e| e.at).min();
    for event in batches.iter_mut().flat_map(|b| &mut b.events) {
        if !in_time(event, time) {
            event.at = oldest.unwrap_or(time);
        }
    }
}

fn fits(id: Uuid, batches: &[Batch]) -> bool {
    batches.len() <= MAX_BATCHES
        && serde_json::to_vec(&(id, batches)).is_ok_and(|bytes| bytes.len() <= MAX_BYTES)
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
            app_version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            local: url.starts_with("http://"),
        })
    }
    events.clear();
    trim(id, batches, now());
    save(path, id, batches)
}
fn save(path: &Path, id: Uuid, batches: &[Batch]) {
    if let Ok(bytes) = serde_json::to_vec(&(id, batches)) {
        storage::write(path, &bytes);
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
        match delivery::send(url, id, batch) {
            Err(()) => break,
            Ok(None) => {}
            Ok(Some(json)) => {
                storage::sent(path, id, json);
                if !storage::confirm(path, id, &batch.events) {
                    break;
                }
            }
        }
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
    fn sample_batch(path: &Path, id: Uuid, url: &str) -> Vec<Batch> {
        let mut batches = vec![];
        let mut events = vec![Event {
            at: now(),
            kind: crate::telemetry::Metric::FirstProjectOpened,
            value: None,
            reason: None,
            provider: None,
            adapter: None,
        }];
        store(path, id, url, &mut batches, &mut events);
        batches
    }

    #[test]
    fn queued_channel_survives_switch() -> anyhow::Result<()> {
        use crate::telemetry::Channel;
        let id = Uuid::new_v4();
        let path = std::env::temp_dir().join(id.to_string());
        let url = "https://example.org/v1/events";
        let mut batches = sample_batch(&path, id, url);
        batches[0].channel = Some(if guard::channel() == Channel::Stable {
            Channel::Beta
        } else {
            Channel::Stable
        });
        save(&path, id, &batches);
        let loaded = load(&path, id, url);
        std::fs::remove_file(path)?;
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].channel, batches[0].channel);
        Ok(())
    }

    #[test]
    fn queue_versions_and_legacy_batches() -> anyhow::Result<()> {
        let id = Uuid::new_v4();
        let path = std::env::temp_dir().join(id.to_string());
        let url = "https://example.org/v1/events";
        let batches = sample_batch(&path, id, url);
        let mut serialized = serde_json::to_value(&batches)?;
        assert_eq!(serialized[0]["app_version"], env!("CARGO_PKG_VERSION"));
        serialized[0]["app_version"] = serde_json::json!("0.11.0+local");
        std::fs::write(&path, serde_json::to_vec(&(id, &serialized))?)?;
        assert!(load(&path, id, url).is_empty());
        serialized[0]
            .as_object_mut()
            .ok_or_else(|| anyhow::anyhow!("batch"))?
            .remove("app_version");
        std::fs::write(&path, serde_json::to_vec(&(id, serialized))?)?;
        assert_eq!(load(&path, id, url).len(), 1);
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn expired_milestone_survives_its_batch_with_a_day_the_receiver_accepts() -> anyhow::Result<()>
    {
        let id = Uuid::new_v4();
        let path = std::env::temp_dir().join(id.to_string());
        let url = "https://example.org/v1/events";
        for with_newer in [false, true] {
            let mut batches = sample_batch(&path, id, url);
            let mut event = batches[0].events[0];
            batches[0].events[0].at = now() - WEEK;
            event.kind = Metric::TimeBoard;
            event.at = now() - WEEK;
            batches[0].events.push(event);
            event.at = now() - 86400;
            if with_newer {
                let mut newer = vec![];
                store(&path, id, url, &mut newer, &mut vec![event]);
                batches.append(&mut newer);
            }
            save(&path, id, &batches);
            let mut loaded = load(&path, id, url);
            store(&path, id, url, &mut loaded, &mut vec![]);
            let events: Vec<_> = loaded.iter().flat_map(|b| &b.events).copied().collect();
            let milestones: Vec<_> = events
                .iter()
                .filter(|e| storage::milestone(e.kind))
                .collect();
            assert_eq!(milestones.len(), 1);
            assert!(events.iter().all(|e| in_time(e, now())));
            // The receiver tells a new install by the milestone's day: it can't follow the counters.
            assert!(events.iter().all(|e| milestones[0].at <= e.at));
            assert_eq!(events.len(), if with_newer { 2 } else { 1 });
        }
        std::fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn milestones_go_first_in_the_order_they_were_reached() -> anyhow::Result<()> {
        use Metric::{AppFirstLaunch, OnboardingCompleted, TimeBoard, TimeChat};
        let id = Uuid::new_v4();
        let path = std::env::temp_dir().join(id.to_string());
        let url = "https://example.org/v1/events";
        let mut batches = sample_batch(&path, id, url);
        let event = batches.remove(0).events[0];
        for kinds in [
            &[TimeChat][..],
            &[TimeBoard, AppFirstLaunch],
            &[OnboardingCompleted],
        ] {
            let mut events = kinds.iter().map(|&kind| Event { kind, ..event }).collect();
            store(&path, id, url, &mut batches, &mut events);
        }
        let first: Vec<_> = load(&path, id, url)
            .iter()
            .map(|b| b.events[0].kind)
            .collect();
        std::fs::remove_file(path)?;
        assert_eq!(first, [TimeBoard, OnboardingCompleted, TimeChat]);
        Ok(())
    }

    #[test]
    fn oversized_buffer_sends_old_milestones_first_with_their_dates() -> anyhow::Result<()> {
        let id = Uuid::new_v4();
        let path = std::env::temp_dir().join(id.to_string());
        let url = "https://example.org/v1/events";
        let mut batches = sample_batch(&path, id, url);
        batches[0].events[0].at = now() - 3600;
        let (first, reached) = (batches[0].batch_id, batches[0].events[0]);
        // The longest event: 90 full batches of it pass the file limit before the batch limit.
        let event = Event {
            at: now(),
            kind: Metric::DebugLaunchAgent,
            value: Some(crate::telemetry::EventValue::Session20To60m),
            reason: Some(crate::telemetry::ErrorReason::NetworkTimeout),
            provider: Some(crate::telemetry::AgentProvider::Claude),
            adapter: Some(crate::telemetry::DebugAdapterKind::Codelldb),
        };
        batches[0].events.push(event);
        for _ in 0..90 {
            store(&path, id, url, &mut batches, &mut vec![event; 128]);
        }
        let loaded = load(&path, id, url);
        std::fs::remove_file(path)?;
        assert!(loaded.len() < 90);
        assert_eq!(loaded.len(), batches.len());
        assert_eq!(loaded[0].batch_id, first);
        assert_eq!(loaded[0].events, [reached]);
        assert!(loaded[1..].iter().all(|b| b.events.len() == 128));
        Ok(())
    }
}
