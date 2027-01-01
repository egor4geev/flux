use super::{
    super::{Metric, Metric::*},
    queue,
};
use std::{collections::HashSet, fs, path::Path, sync::Mutex, time::UNIX_EPOCH};
use uuid::Uuid;

pub(super) static CACHE: Mutex<(Option<Uuid>, Option<u64>, Option<String>)> =
    Mutex::new((None, None, None));
pub(super) static DISK: Mutex<()> = Mutex::new(());
pub(super) fn write(path: &Path, data: &[u8]) -> bool {
    let temp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    if fs::write(&temp, data)
        .and_then(|_| fs::rename(&temp, path))
        .is_ok()
    {
        true
    } else {
        let _ = fs::remove_file(temp);
        false
    }
}

pub(super) fn valid(id: Uuid) -> bool {
    id.get_version_num() == 4 && id.get_variant() == uuid::Variant::RFC4122
}

pub(super) fn read(path: &Path, max: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut data = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(max + 1)
        .read_to_end(&mut data)
        .ok()?;
    (data.len() <= max as usize).then_some(data)
}

fn known_identity(path: &Path) -> Option<Uuid> {
    read(&path.with_file_name("telemetry-id"), 64)
        .and_then(|bytes| Uuid::parse_str(std::str::from_utf8(&bytes).ok()?.trim()).ok())
        .filter(|id| valid(*id))
}

/// The stored ID, or a new one. Someone who used Flux before telemetry has passed the whole
/// funnel: `legacy` marks it before the ID appears, so a failure in between can't make them new.
fn identity_or_create(path: &Path, legacy: bool) -> Option<Uuid> {
    if let Some(id) = known_identity(path) {
        return Some(id);
    }
    let id = read(path, 1024 * 1024)
        .and_then(|data| serde_json::from_slice::<(Uuid, serde::de::IgnoredAny)>(&data).ok())
        .map(|pair| pair.0)
        .filter(|id| valid(*id))
        .unwrap_or_else(Uuid::new_v4);
    let file = path.with_file_name("telemetry-id");
    fs::create_dir_all(file.parent()?).ok()?;
    if legacy && !save_milestones(path, id, &MILESTONES.into_iter().collect()) {
        return None;
    }
    write(&file, id.to_string().as_bytes()).then_some(id)
}

pub(super) fn reset(path: &Path, id: Uuid) -> bool {
    if !write(
        &path.with_file_name("telemetry-id"),
        id.to_string().as_bytes(),
    ) {
        return false;
    }
    for file in [
        "usage-buffer.json",
        "telemetry-last-sent.json",
        "telemetry-milestones.json",
    ] {
        let _ = fs::remove_file(path.with_file_name(file));
    }
    true
}

pub(super) fn load_cache(path: &Path, id: Uuid) {
    let file = path.with_file_name("telemetry-last-sent.json");
    let json = read(&file, 65536)
        .and_then(|s| String::from_utf8(s).ok())
        .filter(|s| {
            serde_json::from_str::<serde_json::Value>(s)
                .is_ok_and(|v| v["install_id"] == id.to_string())
        });
    let at = json.as_ref().and_then(|_| {
        fs::metadata(file)
            .ok()?
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs())
    });
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if cache.0.is_none() {
        *cache = (Some(id), at, json)
    }
}

pub(super) fn sent(path: &Path, id: Uuid, json: String) {
    let _disk = DISK.lock().unwrap_or_else(|e| e.into_inner());
    if CACHE.lock().unwrap_or_else(|e| e.into_inner()).0 != Some(id) {
        return;
    }
    write(
        &path.with_file_name("telemetry-last-sent.json"),
        json.as_bytes(),
    );
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if cache.0 == Some(id) {
        *cache = (Some(id), Some(queue::now()), Some(json));
    }
}

pub(super) fn milestones(path: &Path, id: Uuid) -> HashSet<Metric> {
    read(&path.with_file_name("telemetry-milestones.json"), 4096)
        .and_then(|data| serde_json::from_slice::<(Uuid, HashSet<Metric>)>(&data).ok())
        .filter(|v| v.0 == id)
        .map(|v| v.1)
        .unwrap_or_default()
}

pub(super) const MILESTONES: [Metric; 10] = [
    AppFirstLaunch,
    OnboardingCompleted,
    OnboardingSkipped,
    FirstProjectOpened,
    FirstAgentConnected,
    FirstAgentTurnCompleted,
    FirstBoardShown,
    FirstDiffReviewed,
    FirstCommitMade,
    FirstRunOrDebug,
];

pub(super) fn milestone(kind: Metric) -> bool {
    MILESTONES.contains(&kind)
}

pub(super) fn startup_identity(path: &Path, first_run: bool) -> Option<Uuid> {
    identity_or_create(path, !first_run)
}

#[cfg(test)]
pub(super) fn identity(path: &Path) -> Option<Uuid> {
    identity_or_create(path, false)
}

fn save_milestones(path: &Path, id: Uuid, seen: &HashSet<Metric>) -> bool {
    serde_json::to_vec(&(id, seen))
        .is_ok_and(|data| write(&path.with_file_name("telemetry-milestones.json"), &data))
}

pub(super) fn confirm(path: &Path, id: Uuid, events: &[super::super::Event]) -> bool {
    if !events.iter().any(|event| milestone(event.kind)) {
        return true;
    }
    let mut delivered = milestones(path, id);
    delivered.extend(
        events
            .iter()
            .map(|event| event.kind)
            .filter(|kind| milestone(*kind)),
    );
    save_milestones(path, id, &delivered)
}

#[test]
fn upgrade_skips_all_milestones() -> anyhow::Result<()> {
    for (first, existing, count) in [(false, false, 10), (true, false, 0), (false, true, 0)] {
        let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let path = dir.join("usage-buffer.json");
        if existing {
            assert!(identity(&path).is_some());
        }
        let id = startup_identity(&path, first).ok_or_else(|| anyhow::anyhow!("id"))?;
        let seen = milestones(&path, id);
        fs::remove_dir_all(dir)?;
        assert_eq!(seen.len(), count);
        assert!(seen.into_iter().all(milestone));
    }
    Ok(())
}

#[test]
fn failed_upgrade_never_makes_a_new_user() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(Uuid::new_v4().to_string());
    let path = dir.join("usage-buffer.json");
    let marks = dir.join("telemetry-milestones.json");
    let file = dir.join("telemetry-id");
    // A directory in place of the file makes the write fail.
    fs::create_dir_all(&marks)?;
    assert!(startup_identity(&path, false).is_none());
    assert!(!file.exists());
    fs::remove_dir(&marks)?;
    let id = startup_identity(&path, false).ok_or_else(|| anyhow::anyhow!("id"))?;
    assert_eq!(milestones(&path, id).len(), MILESTONES.len());

    // Flux stopped between the two writes.
    fs::remove_file(&file)?;
    let id = startup_identity(&path, false).ok_or_else(|| anyhow::anyhow!("id"))?;
    assert_eq!(milestones(&path, id).len(), MILESTONES.len());
    fs::remove_dir_all(dir)?;
    Ok(())
}
