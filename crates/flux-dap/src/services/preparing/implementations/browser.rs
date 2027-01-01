//! The browser of a development server's page.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use flux_lsp::install;
use serde_json::{Value, json};

use crate::services::preparing::Task;

const NONE: &str = "Chrome or Edge isn't installed: only the server is debugged, not the page";

/// What the page is opened with: a browser of its own, without the user's tabs and sign-ins. It ends
/// with the session, its folder goes when the next one begins.
pub(in crate::services::preparing) fn page(task: &Task, package: &Path) -> Option<Value> {
    let Some(kind) = installed(task) else {
        task.warn(NONE);
        return None;
    };
    let mut page = json!({
        "type": kind,
        "url": "{url}",
        "webRoot": package,
        "skipFiles": ["<node_internals>/**", "**/node_modules/**"],
        "resolveSourceMapLocations": ["**", "!**/node_modules/**"],
    });
    if let Some(folder) = profile() {
        page["userDataDir"] = folder.to_string_lossy().into();
    }
    // Scenarios run behind the author's work.
    if std::env::var_os("FLUX_SCENARIO_HEADLESS").is_some() {
        page["runtimeArgs"] = json!(["--headless=new"]);
    }
    Some(page)
}

fn installed(task: &Task) -> Option<&'static str> {
    let home = flux_platform::paths::home();
    let applications = |name: &str| {
        let own = home.as_ref().map(|home| home.join("Applications"));
        let mut folders = [Some(PathBuf::from("/Applications")), own]
            .into_iter()
            .flatten();
        cfg!(target_os = "macos") && folders.any(|folder| folder.join(name).is_dir())
    };
    let programs = |path: &str| {
        let mut folders = flux_platform::process::program_dirs();
        // Installed for one user: `%LOCALAPPDATA%\Google\Chrome`.
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        folders.extend(local);
        folders.iter().any(|folder| folder.join(path).is_file())
    };
    let chrome = applications("Google Chrome.app")
        || programs("Google/Chrome/Application/chrome.exe")
        || cfg!(target_os = "linux")
            && ["google-chrome", "google-chrome-stable"]
                .iter()
                .any(|name| task.find(name).is_some());
    let edge = applications("Microsoft Edge.app")
        || programs("Microsoft/Edge/Application/msedge.exe")
        || cfg!(target_os = "linux") && task.find("microsoft-edge").is_some();
    match (chrome, edge) {
        (true, _) => Some("pwa-chrome"),
        (_, true) => Some("pwa-msedge"),
        _ => None,
    }
}

/// A new folder for the browser's own files, named by the process that wants it. Those of processes
/// that are gone, or that this one has made before, are removed.
fn profile() -> Option<PathBuf> {
    let own = std::process::id();
    let folder = install::dir()?.join(".browsers");
    for old in fs::read_dir(&folder).into_iter().flatten().flatten() {
        let name = old.file_name().to_string_lossy().into_owned();
        let Some(pid) = name
            .split('-')
            .next()
            .and_then(|pid| pid.parse::<u32>().ok())
        else {
            continue;
        };
        // One in use has a lock: another window of Flux may be debugging, too.
        let used = ["SingletonLock", "lockfile"];
        let used = used
            .iter()
            .any(|lock| old.path().join(lock).symlink_metadata().is_ok());
        if !(used && pid == own) && (pid == own || !flux_platform::process::alive(pid)) {
            let _ = fs::remove_dir_all(old.path());
        }
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let profile = folder.join(format!("{own}-{nanos}"));
    fs::create_dir_all(&profile).ok()?;
    Some(profile)
}
