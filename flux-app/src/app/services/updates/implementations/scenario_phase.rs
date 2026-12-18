use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_update::install::Prepared;
use flux_update::{Manifest, Version};

use crate::app::services::updates::{Phase, Updates};

/// `FLUX_SCENARIO_UPDATE=downloading:0.42` (or `preparing`, `ready`) with `FLUX_UPDATE_FEED`: the
/// status bar shows that phase of the feed's version from the start — a scenario can't hold a real
/// download still for a screenshot.
#[cfg(feature = "scenario")]
pub(in crate::app::services::updates) fn scenario_phase(updates: &mut Updates) {
    let Ok(phase) = std::env::var("FLUX_SCENARIO_UPDATE") else {
        return;
    };
    let version = std::env::var("FLUX_UPDATE_FEED")
        .ok()
        .map(|feed| feed.trim_start_matches("file://").to_string())
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| Manifest::parse(&bytes).ok())
        .map(|manifest| {
            updates.release = Some(manifest.clone());
            manifest.version
        })
        .unwrap_or_else(|| Version::new(0, 2, 0));
    let (name, fraction) = phase.split_once(':').unwrap_or((phase.as_str(), "0"));
    updates.phase = match name {
        "downloading" => {
            let total = 31_457_280;
            let fraction: f64 = fraction.parse().unwrap_or(0.);
            Phase::Downloading {
                version,
                done: (total as f64 * fraction) as u64,
                total,
                cancel: Arc::new(AtomicBool::new(false)),
            }
        }
        "preparing" => Phase::Preparing { version },
        "ready" => Phase::Ready(Prepared {
            app: PathBuf::from("/tmp/Flux.app"),
            target: PathBuf::from("/Applications/Flux.app"),
            version,
        }),
        _ => Phase::Idle,
    };
}
