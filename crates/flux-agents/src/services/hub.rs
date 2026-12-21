//! Remote event delivery, limits probes, transcripts, project paths, images and turn diffs.

use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc::Receiver};
use std::time::{Duration, Instant};

use flux_agent::{AgentFactory, AgentSettings, EntryId, ImageAttachment, RateLimits, Session};
use flux_plugin::claude_remote::{
    self as remote, Limits, NewSession, RemoteEvent, RemoteProject, TranscriptItem,
};

use crate::model::hub::{relative, transcript_items};

/// Posts an event to the plugins that watch (the power's too, [`flux_base::power`]).
pub fn post(event: RemoteEvent) {
    #[cfg(feature = "scenario")]
    log_event(None, &event);
    remote::broadcast(event);
}

fn post_to(plugin: &str, event: RemoteEvent) {
    #[cfg(feature = "scenario")]
    log_event(Some(plugin), &event);
    remote::send_to(plugin, event);
}

/// The user chose a plugin's action at a session in the pult: only that plugin hears it.
pub fn run_action(plugin: &str, session: String, action: String) {
    post_to(plugin, RemoteEvent::Action { session, action });
}

/// Restores each file in `jobs` back to its pre-turn contents on a background thread.
pub(crate) fn restore_originals(jobs: &[(PathBuf, Option<Arc<str>>)]) -> Vec<String> {
    flux_git_ui::commit_panel::restore_originals(jobs)
}

/// Waits for the parallel limits probes on a background thread with one shared deadline.
pub(crate) fn collect_limits(
    receivers: Vec<(String, Receiver<Result<Limits, String>>)>,
    wait: Duration,
) -> (Vec<Limits>, Vec<String>) {
    let mut collected = Vec::new();
    let mut errors = Vec::new();
    // One deadline for all: the probes run side by side.
    let deadline = Instant::now() + wait;
    for (id, rx) in receivers {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(Ok(limits)) => collected.push(limits),
            Ok(Err(err)) => errors.push(format!("{id}: {err}")),
            Err(_) => {}
        }
    }
    (collected, errors)
}

/// Fetches one agent's limits on a background thread.
pub(crate) fn probe_limits(
    factory: Arc<dyn AgentFactory>,
    agent_settings: AgentSettings,
    name_bg: String,
) -> Result<RateLimits, String> {
    match factory.fetch_limits(&agent_settings) {
        Ok(Some(limits)) => Ok(limits),
        Ok(None) => Err(format!("{name_bg} doesn't know the limits yet")),
        Err(err) => Err(err.to_string()),
    }
}

/// Reads a saved session and selects its last messages on a background thread.
pub(crate) fn read_transcript(
    factory: Arc<dyn AgentFactory>,
    agent_settings: AgentSettings,
    cwd: PathBuf,
    saved_id: String,
    count: usize,
) -> Result<Vec<TranscriptItem>, String> {
    factory
        .load_session(&agent_settings, &cwd, &saved_id)
        .map(|model| transcript_items(&model.entries, count))
        .map_err(|err| err.to_string())
}

/// Combines open project roots with recent projects from disk, deduplicating by canonical path.
pub(crate) fn projects_with_recent(open: Vec<PathBuf>, recent: Vec<PathBuf>) -> Vec<RemoteProject> {
    let project = |path: &Path, open: bool| RemoteProject {
        path: path.to_string_lossy().into_owned(),
        name: path
            .file_name()
            .map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy())
            .into_owned(),
        open,
    };
    let canonical =
        |path: &Path| flux_platform::path_style::canonicalize(path).unwrap_or(path.to_path_buf());
    let mut list: Vec<RemoteProject> = open.iter().map(|path| project(path, true)).collect();
    let mut known: Vec<PathBuf> = open.iter().map(|path| canonical(path)).collect();
    for path in recent {
        let path = canonical(&path);
        if !known
            .iter()
            .any(|known| flux_platform::same_path(known, &path))
        {
            list.push(project(&path, false));
            known.push(path);
        }
    }
    list
}

/// Resolves and checks the requested project directory on the hub's thread.
pub(crate) fn project_root(new: &NewSession) -> Option<PathBuf> {
    // As the windows name their projects (`/tmp` is `/private/tmp` on macOS).
    let root = flux_platform::path_style::canonicalize(Path::new(&new.project))
        .unwrap_or_else(|_| PathBuf::from(&new.project));
    root.is_dir().then_some(root)
}

/// Builds the turn diff on the hub's thread, reading missing file contents from disk.
pub(crate) fn turn_diff(model: &Session, end: EntryId) -> String {
    let cwd = &model.info.cwd;
    let mut diff = String::new();
    for file in model.turn_restores(end) {
        let after = file
            .after
            .clone()
            .or_else(|| std::fs::read_to_string(&file.path).ok())
            .unwrap_or_default();
        diff.push_str(&flux_git_ui::commit_panel::unified_diff(
            &relative(&file.path, cwd),
            file.before.as_deref().unwrap_or(""),
            &after,
        ));
    }
    diff
}

/// Reads the plugin's images in order on the hub's thread.
pub(crate) fn read_images(images: &[String]) -> Result<Vec<ImageAttachment>, String> {
    images
        .iter()
        .map(|path| read_image(Path::new(path)))
        .collect::<Result<Vec<_>, _>>()
}

/// A picture larger than this isn't sent (as the chat's field: the CLI scales the rest).
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;

/// A picture a plugin sends: the formats the chat's field takes.
fn read_image(path: &Path) -> Result<ImageAttachment, String> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let media_type = match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return Err("Only PNG, JPEG, GIF and WebP pictures can be sent".into()),
    };
    let data = std::fs::read(path).map_err(|err| format!("{}: {err}", path.display()))?;
    if data.len() > MAX_IMAGE_BYTES {
        return Err("The picture is larger than 10 MB".into());
    }
    Ok(ImageAttachment {
        media_type: media_type.to_string(),
        data: data.into(),
    })
}

// --- Scenarios ---

/// `FLUX_HUB_LOG=<file>`: every event the hub posts, a line each after the milliseconds since the
/// app started (scenarios check the flows and the pace).
#[cfg(feature = "scenario")]
fn log_event(plugin: Option<&str>, event: &RemoteEvent) {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let Some(path) = std::env::var_os("FLUX_HUB_LOG") else {
        return;
    };
    let ms = START.get_or_init(Instant::now).elapsed().as_millis();
    let summary = match event {
        RemoteEvent::Images { session, images } => {
            let items: Vec<String> = images
                .iter()
                .map(|img| {
                    format!(
                        "{}({}B, {:?})",
                        img.media_type,
                        img.data.len(),
                        img.filename.as_deref().unwrap_or("")
                    )
                })
                .collect();
            format!(
                "Images {{ session: {session:?}, count: {}, items: [{}] }}",
                images.len(),
                items.join(", ")
            )
        }
        other => format!("{other:?}"),
    };
    let line = match plugin {
        Some(plugin) => format!("{ms}\tTO {plugin} {summary}\n"),
        None => format!("{ms}\t{summary}\n"),
    };
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = file.write_all(line.as_bytes());
    }
}
