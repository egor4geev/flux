use std::time::Duration;

use gpui::{App, AppContext as _, Context, Entity, actions};

use crate::app::services::updates::{
    GlobalUpdates, Mode, Updates, install_on_quit, install_update, open_release_page,
    show_release_notes, skip_update,
};
use crate::workspace::Workspace;

actions!(
    updates,
    [
        /// Asks GitHub for a newer Flux now and answers whatever it finds (the Flux menu).
        CheckForUpdates,
        /// The release notes of the version found (a card's What's New).
        ShowReleaseNotes,
        /// Downloads the version found and restarts into it.
        InstallUpdate,
        /// No more automatic offers of the version found.
        SkipUpdate,
        /// Stops the download in progress.
        CancelUpdate,
        /// Quits Flux to finish an update already downloaded.
        RestartToUpdate,
        /// The page of the version found on GitHub: its notes and its installer.
        OpenReleasePage,
    ]
);

/// The first automatic check: after the windows have opened and settled.
pub(in crate::app::services::updates) const STARTUP_DELAY: Duration = Duration::from_secs(5);

/// Automatic checks come this often.
pub(in crate::app::services::updates) const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// A launch checks unless the last check is younger than this: relaunching Flux a few times in a
/// row shouldn't spend GitHub's unauthenticated request limit (60 an hour).
pub(in crate::app::services::updates) const LAUNCH_FLOOR: Duration = Duration::from_secs(60 * 60);

/// The checking loop looks at the clock and the settings at least this often (a switch turned on,
/// a Mac waking up after a day asleep).
pub(in crate::app::services::updates) const WAKE: Duration = Duration::from_secs(60 * 60);

/// The updates of the app, once [`init`] has run.
pub fn updates(cx: &App) -> Option<Entity<Updates>> {
    cx.try_global::<GlobalUpdates>()
        .map(|global| global.0.clone())
}

pub fn init(cx: &mut App) {
    cx.on_action(|_: &CheckForUpdates, cx| with_updates(cx, |u, cx| u.check(Mode::Manual, cx)));
    cx.on_action(|_: &ShowReleaseNotes, cx| show_release_notes(cx));
    cx.on_action(|_: &InstallUpdate, cx| install_update(cx));
    cx.on_action(|_: &SkipUpdate, cx| skip_update(cx));
    cx.on_action(|_: &CancelUpdate, cx| with_updates(cx, |u, cx| u.cancel(cx)));
    cx.on_action(|_: &RestartToUpdate, cx| with_updates(cx, |u, cx| u.restart(cx)));
    cx.on_action(|_: &OpenReleasePage, cx| open_release_page(cx));

    let updates = cx.new(Updates::new);
    cx.set_global(GlobalUpdates(updates.clone()));
    // Every window's status bar shows the download.
    cx.observe_new(move |_: &mut Workspace, _, cx: &mut Context<Workspace>| {
        cx.observe(&updates, |_, _, cx| cx.notify()).detach();
    })
    .detach();
    // Quitting to restart: the helper swaps the bundles once this process has exited.
    cx.on_app_quit(|cx| {
        install_on_quit(cx);
        async {}
    })
    .detach();
}

pub(in crate::app::services::updates) fn with_updates(
    cx: &mut App,
    f: impl FnOnce(&mut Updates, &mut Context<Updates>),
) {
    if let Some(updates) = updates(cx) {
        updates.update(cx, f);
    }
}
