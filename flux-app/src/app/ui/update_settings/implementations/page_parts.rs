use flux_update::Channel;
use gpui::{App, Window};

use crate::base::theme::UiColors;
use crate::i18n::tr;

/// The release notes in place of the Settings (one dialog at a time).
pub(in crate::app::ui::update_settings) fn show_notes(
    manifest: flux_update::Manifest,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(handle) = window
        .window_handle()
        .downcast::<crate::workspace::Workspace>()
    else {
        return;
    };
    cx.defer(move |cx| {
        handle
            .update(cx, |workspace, window, cx| {
                crate::app::update_notes::open(workspace, manifest, window, cx)
            })
            .ok();
    });
}

pub fn channel_label(channel: Channel) -> &'static str {
    match channel {
        Channel::Stable => tr("Stable"),
        Channel::Beta => tr("Beta"),
    }
}

pub fn channel_color(channel: Channel, ui: UiColors) -> gpui::Hsla {
    match channel {
        Channel::Stable => ui.success,
        Channel::Beta => ui.warning,
    }
}
