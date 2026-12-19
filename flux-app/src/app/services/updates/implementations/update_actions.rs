use flux_update::Manifest;
use flux_update::install::{self, CannotInstall};
use gpui::App;

#[cfg(doc)]
use crate::app::services::updates::Updates;
use crate::app::services::updates::{
    Phase, active_workspace_window, in_active_workspace, updates, with_updates,
};
use crate::app::update_notes;
use crate::base::dialog::Dialog;
use crate::i18n::{tr, trf};

// --- The actions ---

pub(in crate::app::services::updates) fn show_release_notes(cx: &mut App) {
    if let Some(manifest) = updates(cx).and_then(|updates| updates.read(cx).release.clone()) {
        open_notes(manifest, cx);
    }
}

/// The release notes of `manifest` in the active project window (after the current update: the
/// notes read [`Updates`]).
pub(in crate::app::services::updates) fn open_notes(manifest: Manifest, cx: &mut App) {
    in_active_workspace(cx, move |workspace, window, cx| {
        update_notes::open(workspace, manifest, window, cx)
    });
}

/// Update and Restart: from a card, the release notes, Settings.
pub fn install_update(cx: &mut App) {
    let window = active_workspace_window(cx);
    with_updates(cx, |updates, cx| updates.install(window, cx));
}

pub fn skip_update(cx: &mut App) {
    with_updates(cx, |updates, cx| updates.skip(cx));
}

pub fn restart_to_update(cx: &mut App) {
    with_updates(cx, |updates, cx| updates.restart(cx));
}

pub fn cancel_update(cx: &mut App) {
    with_updates(cx, |updates, cx| updates.cancel(cx));
}

pub(in crate::app::services::updates) fn open_release_page(cx: &mut App) {
    let Some(manifest) = updates(cx).and_then(|updates| updates.read(cx).release.clone()) else {
        return;
    };
    cx.open_url(&release_page(&manifest));
}

/// The page of a release: its notes, its downloads.
pub fn release_page(manifest: &Manifest) -> String {
    manifest
        .notes_url
        .clone()
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| flux_update::release_page(&manifest.version))
}

/// Flux can't replace itself here: why, and the way to update by hand.
pub(in crate::app::services::updates) fn explain_cannot_install(
    reason: CannotInstall,
    manifest: Manifest,
    window: Option<gpui::AnyWindowHandle>,
    cx: &mut App,
) {
    let message = match &reason {
        // Windows: Flux is a folder with Flux.exe, the installer's or an unpacked zip's.
        CannotInstall::NotBundled if cfg!(windows) => tr(
            "This Flux isn't a released Flux.exe (a build from the sources). Download the new version from its release page.",
        )
        .to_string(),
        CannotInstall::NotBundled => tr(
            "This Flux doesn't run from an app bundle (a build from the sources). Download the new version from its release page.",
        )
        .to_string(),
        CannotInstall::ReadOnly(folder) if cfg!(windows) => trf(
            "Flux can't write to {0}. Download the installer of the new version and run it: it installs Flux in your own folder.",
            &[&flux_platform::paths::tilde(folder)],
        ),
        CannotInstall::ReadOnly(folder) => trf(
            "Flux can't write to {0}. Download the new version and replace Flux yourself, or move Flux to a folder you can change, such as Applications.",
            &[&flux_platform::paths::tilde(folder)],
        ),
        CannotInstall::Translocated => tr(
            "Flux runs from the disk image or another read-only place. Move Flux to the Applications folder, open it from there and update again.",
        )
        .to_string(),
    };
    let download = manifest
        .platform()
        .and_then(|platform| platform.installer.clone())
        .unwrap_or_else(|| release_page(&manifest));
    let Some(window) = window.or_else(|| active_workspace_window(cx)) else {
        cx.open_url(&download);
        return;
    };
    // An action's handler runs while its window is being updated: the dialog comes after.
    cx.defer(move |cx| show_cannot_install(window, message, download, cx));
}

fn show_cannot_install(
    window: gpui::AnyWindowHandle,
    message: String,
    download: String,
    cx: &mut App,
) {
    window
        .update(cx, |_, window, cx| {
            let answer = Dialog::warning(tr("Flux can't update itself here"))
                .message(message)
                .primary(tr("Download…"))
                .cancel(tr("Cancel"))
                .show(window, cx);
            cx.spawn(async move |cx| {
                if answer.await == Some(0) {
                    cx.update(|cx| cx.open_url(&download)).ok();
                }
            })
            .detach();
        })
        .ok();
}

/// Right before the process exits: the update downloaded for a restart goes in.
pub(in crate::app::services::updates) fn install_on_quit(cx: &mut App) {
    let Some(updates) = updates(cx) else {
        return;
    };
    let updates = updates.read(cx);
    if !updates.restart_requested {
        return;
    }
    let Phase::Ready(prepared) = &updates.phase else {
        return;
    };
    match install::schedule(prepared, std::process::id(), &[]) {
        Ok(()) => log::info!(
            "updates: installing Flux {} after quitting",
            prepared.version
        ),
        Err(error) => log::error!("updates: can't install Flux {}: {error}", prepared.version),
    }
}
