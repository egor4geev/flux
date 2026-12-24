//! Settings → Memory: what holds Flux's memory ([`MemorySettingsPage`]).

use gpui::prelude::*;

use crate::app::memory_settings::{self, MemorySettingsPage};
use crate::base::icons::IconName;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::implementations::pages::view_as;
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::View {
        make: |_, _, window, cx| cx.new(|cx| MemorySettingsPage::new(window, cx)).into(),
        // The report refreshes only while it shows.
        shown: |view, shown, cx| {
            if let Some(page) = view_as::<MemorySettingsPage>(view) {
                page.update(cx, |page, cx| page.set_shown(shown, cx));
            }
        },
    };
    let icon = PageIcon::Named(IconName::Gauge);
    Page::new(Section::Memory, Group::Flux, tr("Memory"), icon, body)
        .lead(tr(
            "How much memory Flux takes and what holds it. The numbers refresh every 2 seconds while this page is open.",
        ))
        .params(|_, _, cx| memory_settings::params(cx))
}
