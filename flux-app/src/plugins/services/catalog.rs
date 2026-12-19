//! Package downloads and scenario inputs for the Marketplace.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use flux_plugin::catalog::{self, IndexEntry};
use futures::channel::mpsc::UnboundedSender;

use crate::plugins::model::catalog::{InstallProgress, Step};

/// Downloads a package and sends progress and completion from the background executor.
pub(in crate::plugins) fn download(
    entry: IndexEntry,
    progress: InstallProgress,
    sender: UnboundedSender<Step>,
) {
    let mut last = Instant::now();
    let result = catalog::download(&entry, &progress.cancel, &mut |done, total| {
        progress.done.store(done, Ordering::Relaxed);
        progress.total.store(total, Ordering::Relaxed);
        if last.elapsed() >= Duration::from_millis(100) {
            last = Instant::now();
            let _ = sender.unbounded_send(Step::Progress);
        }
    });
    let _ = sender.unbounded_send(Step::Done(result));
}

/// Reads the scenario's installation target on the window thread at startup.
#[cfg(feature = "scenario")]
pub(in crate::plugins) fn scenario_install() -> Option<String> {
    std::env::var("FLUX_SCENARIO_CATALOG_INSTALL").ok()
}

/// Reads the scenario's plugin on the window thread at startup.
#[cfg(feature = "scenario")]
pub(in crate::plugins) fn scenario_plugin() -> Result<String, std::env::VarError> {
    std::env::var("FLUX_SCENARIO_CATALOG_PLUGIN")
}

/// Reads the scenario's tab on the window thread at startup.
#[cfg(feature = "scenario")]
pub(in crate::plugins) fn scenario_tab() -> Result<String, std::env::VarError> {
    std::env::var("FLUX_SCENARIO_CATALOG_TAB")
}
