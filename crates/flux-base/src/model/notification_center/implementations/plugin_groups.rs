//! The groups of notifications, plugins' too, and how each one is shown.

use gpui::{App, Global};

use crate::api::GroupInfo;
use crate::model::notification_center::{Display, NotificationGroup, PluginGroups};
use crate::notifications::{CardLife, LONG, Notification, SHORT};
use crate::settings;

impl Global for PluginGroups {}

/// Registers a plugin's group (again — replaces it): its notifications get a title, a default
/// display, and a row in Settings → Notifications.
pub fn register_group(info: GroupInfo, cx: &mut App) {
    let groups = &mut cx.default_global::<PluginGroups>().0;
    groups.retain(|known| known.group != info.group);
    groups.push(info);
}

/// Every group, in the order of the settings page: the built-in ones, then the plugins'.
pub fn groups(cx: &App) -> Vec<GroupInfo> {
    let built_in = NotificationGroup::BUILT_IN
        .into_iter()
        .map(|group| GroupInfo {
            title: group.title(),
            default_display: Display::default(),
            group,
        });
    let plugins = cx
        .try_global::<PluginGroups>()
        .map(|groups| groups.0.clone())
        .unwrap_or_default();
    built_in.chain(plugins).collect()
}

/// How `group`'s notifications are shown: the user's choice, else the group's default.
pub fn display_of(group: &NotificationGroup, cx: &App) -> Display {
    settings::notification_display(&group.key(), cx).unwrap_or_else(|| default_display(group, cx))
}

fn default_display(group: &NotificationGroup, cx: &App) -> Display {
    match group {
        NotificationGroup::Plugin(_) => cx
            .try_global::<PluginGroups>()
            .and_then(|groups| groups.0.iter().find(|info| &info.group == group))
            .map_or(Display::default(), |info| info.default_display),
        _ => Display::default(),
    }
}

/// Whether `notification` gets a card, and for how long: none in Do Not Disturb, for a quiet one or
/// for a group shown only in the journal; a sticky group's, an error's (unless made transient) and a running
/// task's stay; the rest go after a few seconds — longer when they offer actions.
pub fn card_life(
    notification: &Notification,
    display: Display,
    do_not_disturb: bool,
) -> Option<CardLife> {
    if do_not_disturb || notification.quiet {
        return None;
    }
    match display {
        Display::LogOnly | Display::Hidden => None,
        Display::StickyBalloon => Some(CardLife::Sticky),
        Display::Balloon if notification.sticky || notification.progress.is_some() => {
            Some(CardLife::Sticky)
        }
        Display::Balloon if notification.actions.is_empty() => Some(CardLife::Timed(SHORT)),
        Display::Balloon => Some(CardLife::Timed(LONG)),
    }
}
