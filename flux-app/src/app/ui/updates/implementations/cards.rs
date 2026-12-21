use crate::app::model::updates::release_date;
use crate::app::ui::updates::{InstallUpdate, ShowReleaseNotes, SkipUpdate};
use crate::base::notification_center::NotificationGroup;
use crate::i18n::{tr, trf};
use flux_update::{Channel, Manifest};
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{App, Context, Window};

use crate::app::services::updates::scenario_without_feed;
use crate::base::notifications::Notification;
use crate::base::settings;
use crate::workspace::Workspace;

// --- Cards and windows ---

/// The project window in front, or the first one.
pub(in crate::app::ui::updates) fn active_workspace_window(
    cx: &App,
) -> Option<gpui::AnyWindowHandle> {
    cx.active_window()
        .into_iter()
        .chain(cx.windows())
        .find(|window| window.downcast::<Workspace>().is_some())
}

pub(in crate::app::ui::updates) fn in_active_workspace(
    cx: &mut App,
    f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) {
    let Some(window) =
        active_workspace_window(cx).and_then(|window| window.downcast::<Workspace>())
    else {
        return;
    };
    cx.defer(move |cx| {
        window.update(cx, f).ok();
    });
}

/// A card in the active project window; with none open yet (the welcome guide alone), in the
/// first one that opens. After the current update: an action's handler runs while its window is
/// being updated.
pub(in crate::app::ui::updates) fn offer(notification: Notification, cx: &mut App) {
    cx.defer(move |cx| offer_now(notification, cx));
}

fn offer_now(notification: Notification, cx: &mut App) {
    if let Some(window) =
        active_workspace_window(cx).and_then(|window| window.downcast::<Workspace>())
    {
        window
            .update(cx, |workspace, _, cx| workspace.notify(notification, cx))
            .ok();
        return;
    }
    let pending = Rc::new(RefCell::new(Some(notification)));
    cx.observe_new(
        move |_: &mut Workspace, _: Option<&mut Window>, cx: &mut Context<Workspace>| {
            let Some(notification) = pending.borrow_mut().take() else {
                return;
            };
            cx.defer(move |cx| {
                if let Some(window) =
                    active_workspace_window(cx).and_then(|window| window.downcast::<Workspace>())
                {
                    window
                        .update(cx, |workspace, _, cx| workspace.notify(notification, cx))
                        .ok();
                }
            });
        },
    )
    .detach();
}

/// The update's cards no longer apply (it is on its way, skipped, or for another channel).
pub(in crate::app::ui::updates) fn dismiss_cards(cx: &mut App) {
    cx.defer(dismiss_cards_now);
}

fn dismiss_cards_now(cx: &mut App) {
    let names = [
        "updates::InstallUpdate",
        "updates::RestartToUpdate",
        "updates::ShowReleaseNotes",
    ];
    for window in cx.windows() {
        if let Some(window) = window.downcast::<Workspace>() {
            window
                .update(cx, |workspace, _, cx| {
                    workspace.dismiss_notifications(&names, cx)
                })
                .ok();
        }
    }
}

/// Flux checks by itself: as the settings say; a scenario only with a feed of its own.
pub(in crate::app::ui::updates) fn automatic(cx: &App) -> bool {
    if scenario_without_feed() {
        return false;
    }
    settings::updates(cx).check_automatically
}

/// The card of a new version.
pub(in crate::app::ui::updates) fn available_card(manifest: &Manifest) -> Notification {
    let date = release_date(&manifest.date);
    let body = match Channel::of(&manifest.version) {
        Channel::Beta => trf("A beta of the next version · released {0}", &[&date]),
        Channel::Stable => trf("Released {0}", &[&date]),
    };
    let mut card = Notification::info(trf("Flux {0} is available", &[&manifest.version]))
        .body(body)
        .action(tr("What's New"), ShowReleaseNotes)
        .action(tr("Update and Restart"), InstallUpdate)
        .action(tr("Skip This Version"), SkipUpdate)
        .group(NotificationGroup::Updates);
    card.sticky = true;
    card
}
