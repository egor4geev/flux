use std::time::Duration;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Window, div, px};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::base::{notifications, settings};
use crate::frame::notifications_panel;
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

/// The bell when its unread count grows: the count bumps (`crate::base::badge`); the icon swings this
/// many times this far to the sides, dying down.
const BELL_SWINGS: f32 = 2.5;
const BELL_SWING: f32 = 2.5;
const BELL_WOBBLE: crate::base::motion::Curve = crate::base::motion::Curve::eased(
    Duration::from_millis(520),
    crate::base::motion::Easing::Linear,
);

impl Workspace {
    /// The bell at the right end of the status bar: the unread count (red with unread errors), the
    /// crossed one while nothing disturbs; a click shows or hides the notifications above it.
    pub(in crate::workspace::chrome) fn render_bell(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let center = self.notification_center.read(cx);
        let unread = center.unread_count();
        // The count grew: the badge bumps and the bell wobbles once (`crate::base::badge`).
        let mut bell = self.bell.get();
        let grew = bell.track(unread, BELL_WOBBLE);
        self.bell.set(bell);
        let bump = crate::base::badge::progress(grew, window);
        let wobble = grew.map_or(1., |since| {
            crate::base::motion::animate(since, BELL_WOBBLE, window)
        });
        // Swings to the sides, dying down.
        let swing =
            BELL_SWING * (wobble * BELL_SWINGS * std::f32::consts::TAU).sin() * (1. - wobble);
        let color = if center.unread_kind() == Some(notifications::NotificationKind::Error) {
            ui.error
        } else {
            ui.accent_text
        };
        let open = self.journal_open;
        let quiet = settings::do_not_disturb(cx);
        let tooltip = match (quiet, unread) {
            (true, _) => tr("Notifications: Do Not Disturb").to_string(),
            (false, 0) => tr("Notifications").to_string(),
            (false, _) => trf("Notifications: {0} new", &[&unread]),
        };
        div()
            .id("status-bell")
            .flex_none()
            .h(px(20.))
            .px_1p5()
            .flex()
            .items_center()
            .gap_1()
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .when(open, |bell| bell.bg(ui.accent_soft))
            .when(!open, |bell| bell.hover(move |style| style.bg(ui.hover)))
            .tooltip(ui::tooltip(tooltip, None))
            .on_click(|_, window, cx| {
                window.dispatch_action(Box::new(notifications_panel::Toggle), cx)
            })
            .child(
                div()
                    .when(swing != 0., |icon| {
                        icon.transform_translate(px(swing), px(0.))
                    })
                    .child(
                        icon(
                            if quiet {
                                IconName::VolumeOff
                            } else {
                                IconName::Bell
                            },
                            if open {
                                ui.accent_text
                            } else if unread > 0 {
                                color
                            } else {
                                ui.text_muted
                            },
                        )
                        .size(px(13.)),
                    ),
            )
            .when(unread > 0, |bell| {
                bell.child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(color)
                        .map(|badge| crate::base::badge::bump_style(badge, bump))
                        .child(if unread > 99 {
                            "99+".to_string()
                        } else {
                            unread.to_string()
                        }),
                )
            })
            .into_any_element()
    }
}
