//! Update downloads, installation, settings files and scenario inputs.
use crate::app::model::updates::{Step, state_path_for};
use flux_update::Manifest;
use flux_update::install::{self, Prepared};
use futures::channel::mpsc;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Resolves the state file from the environment at startup.
pub(in crate::app) fn state_path() -> Option<PathBuf> {
    state_path_for(
        std::env::var_os("FLUX_UPDATES_FILE"),
        std::env::var_os("FLUX_SCENARIO").is_some(),
        flux_platform::paths::home().map(std::ffi::OsString::from),
    )
}

/// Reads the update state on startup, ignoring a missing or unreadable file.
pub(in crate::app) fn read_state(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Through a temporary file and a `rename`: never half-written.
pub(in crate::app) fn write_atomically(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("json.flux-tmp");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, path).inspect_err(|_| {
        std::fs::remove_file(&temp).ok();
    })
}

/// Checks the scenario environment before an automatic update check.
pub(in crate::app) fn scenario_without_feed() -> bool {
    std::env::var_os("FLUX_SCENARIO").is_some()
        && std::env::var_os("FLUX_UPDATE_FEED").is_none_or(|feed| feed.is_empty())
}

/// Reads the optional preview and its local feed at scenario startup.
#[cfg(feature = "scenario")]
pub(in crate::app) fn scenario_feed() -> Option<(String, Option<Manifest>)> {
    let phase = std::env::var("FLUX_SCENARIO_UPDATE").ok()?;
    let manifest = std::env::var("FLUX_UPDATE_FEED")
        .ok()
        .map(|feed| feed.trim_start_matches("file://").to_string())
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| Manifest::parse(&bytes).ok());
    Some((phase, manifest))
}

/// Downloads and prepares the archive on the background executor.
pub(in crate::app) fn download_update(
    manifest: Manifest,
    cancel: Arc<AtomicBool>,
    sender: mpsc::UnboundedSender<Step>,
) -> Result<Prepared, String> {
    // Every per cent, not every chunk: each step redraws the windows.
    let mut shown = None;
    let archive = flux_update::download::download(&manifest, &cancel, &mut |done, total| {
        let percent = (done * 100).checked_div(total);
        if percent != shown || done == total {
            shown = percent;
            sender.unbounded_send(Step::Progress(done, total)).ok();
        }
    })?;
    if cancel.load(Ordering::Relaxed) {
        return Err(flux_update::download::CANCELLED.to_string());
    }
    sender.unbounded_send(Step::Preparing).ok();
    install::prepare(&archive, &manifest.version)
}

/// Schedules replacement by the update helper as Flux quits.
pub(in crate::app) fn schedule_install(prepared: &Prepared) {
    match install::schedule(prepared, std::process::id(), &[]) {
        Ok(()) => log::info!(
            "updates: installing Flux {} after quitting",
            prepared.version
        ),
        Err(error) => log::error!("updates: can't install Flux {}: {error}", prepared.version),
    }
}
