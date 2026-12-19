use std::sync::atomic::Ordering;

use flux_plugin::catalog::{self, IndexEntry};
use flux_plugin::install::Candidate;
use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use gpui::{App, AppContext as _, AsyncApp};

use crate::i18n::trf;
use crate::plugins::model::catalog::{InstallProgress, Step, progress};
use crate::plugins::services::catalog::download;

/// Cancels the download of a plugin being installed.
pub fn cancel(id: &str, cx: &mut App) {
    if let Some(progress) = progress(id, cx) {
        progress.cancel();
    }
}

/// Downloads the package of `entry` (its progress in `progress`, the windows redraw as it goes),
/// checks it and reads the plugin in it: the candidate to install, or `None` when the download was
/// cancelled.
pub(in crate::plugins) async fn download_and_inspect(
    entry: &IndexEntry,
    progress: &InstallProgress,
    cx: &mut AsyncApp,
) -> Result<Option<Candidate>, String> {
    let (sender, mut steps) = unbounded::<Step>();
    {
        let entry = entry.clone();
        let progress = progress.clone();
        cx.background_spawn(async move { download(entry, progress, sender) })
            .detach();
    }
    let mut archive = None;
    while let Some(step) = steps.next().await {
        match step {
            Step::Progress => {
                cx.update(|cx| cx.refresh_windows()).ok();
            }
            Step::Done(result) => {
                archive = Some(result);
                break;
            }
        }
    }
    let archive = match archive.unwrap_or_else(|| Err("The download stopped".into())) {
        Err(reason) if reason == catalog::CANCELLED => return Ok(None),
        other => other?,
    };
    progress.installing.store(true, Ordering::Relaxed);
    cx.update(|cx| cx.refresh_windows()).ok();
    let candidate = cx
        .background_spawn(async move { flux_plugin::install::inspect(&archive) })
        .await?;
    let manifest = &candidate.entry.manifest;
    if manifest.id != entry.id || manifest.version != entry.version {
        return Err(trf(
            "The package holds “{0}” {1}, not the plugin the catalog describes",
            &[&manifest.id, &manifest.version],
        ));
    }
    if let Some(problem) = &candidate.entry.problem {
        return Err(problem.clone());
    }
    Ok(Some(candidate))
}
