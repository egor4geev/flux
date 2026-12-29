use super::{super::Metric, queue};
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

pub(super) fn identity(path: &Path) -> Option<Uuid> {
    let file = path.with_file_name("telemetry-id");
    if let Some(id) = read(&file, 64)
        .and_then(|bytes| Uuid::parse_str(std::str::from_utf8(&bytes).ok()?.trim()).ok())
        .filter(|id| valid(*id))
    {
        return Some(id);
    }
    let id = read(path, 1024 * 1024)
        .and_then(|data| serde_json::from_slice::<(Uuid, serde::de::IgnoredAny)>(&data).ok())
        .map(|pair| pair.0)
        .filter(|id| valid(*id))
        .unwrap_or_else(Uuid::new_v4);
    fs::create_dir_all(file.parent()?).ok()?;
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

pub(super) fn milestone(kind: Metric) -> bool {
    use Metric::*;
    matches!(
        kind,
        AppFirstLaunch
            | OnboardingCompleted
            | OnboardingSkipped
            | FirstProjectOpened
            | FirstAgentConnected
            | FirstAgentTurnCompleted
            | FirstBoardShown
            | FirstDiffReviewed
            | FirstCommitMade
            | FirstRunOrDebug
    )
}
