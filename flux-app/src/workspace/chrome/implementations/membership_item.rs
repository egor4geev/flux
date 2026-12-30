//! The status in Flux in the status bar.

use flux_base::membership::{self, Membership};
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, px};

use crate::base::components as ui;
use crate::base::icons::icon;
use crate::base::motion;
use crate::base::theme::{Theme, UiColors};
use crate::frame::membership::{PLACE, role_name, role_sign};
use crate::frame::settings_view::{self, Section};
use crate::i18n::tr;
use crate::workspace::Workspace;
use crate::workspace::chrome::status_item;

/// The status that has a place in the bar: a plain member has none.
pub(in crate::workspace::chrome) fn membership_in_status_bar(cx: &App) -> Option<Membership> {
    membership::current(cx).filter(|membership| membership.in_status_bar)
}

impl Workspace {
    /// A small pill with the status; a click goes to its block in Settings.
    pub(in crate::workspace::chrome) fn membership_item(
        &self,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let membership = membership_in_status_bar(cx)?;
        let ui = Theme::ui(cx);
        let (sign, tone) = role_sign(membership.role, ui);
        let item = status_item("status-membership", ui)
            .px_2()
            .rounded(px(10.))
            .bg(UiColors::tint(tone, 0.12))
            .tooltip(ui::tooltip(tr("Your status in Flux"), None))
            .on_click(cx.listener(|this, _, window, cx| {
                settings_view::open_at(this, Section::System, PLACE.into(), window, cx)
            }))
            .child(icon(sign, tone).size(px(12.)))
            .child(role_name(&membership));
        Some(motion::Appear::fade().apply("membership-status", item))
    }
}
