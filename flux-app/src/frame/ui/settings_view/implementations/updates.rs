//! Settings → Updates: this version, the check, the channel ([`UpdatesSettingsPage`]).

use gpui::prelude::*;

use crate::app::update_settings::UpdatesSettingsPage;
use crate::base::icons::IconName;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::View {
        make: |_, _, window, cx| cx.new(|cx| UpdatesSettingsPage::new(window, cx)).into(),
        shown: |_, _, _| {},
    };
    let icon = PageIcon::Named(IconName::Update);
    Page::new(Section::Updates, Group::Flux, tr("Updates"), icon, body)
}
