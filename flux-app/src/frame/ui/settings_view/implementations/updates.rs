//! Settings → Updates: this version, the check, the channel ([`UpdatesSettingsPage`]).

use gpui::prelude::*;

use crate::app::update_settings::{self, UpdatesSettingsPage};
use crate::app::updates;
use crate::base::icons::IconName;
use crate::base::params::Extra;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Badge, Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::View {
        make: |_, _, window, cx| cx.new(|cx| UpdatesSettingsPage::new(window, cx)).into(),
        shown: |_, _, _| {},
    };
    let icon = PageIcon::Named(IconName::Refresh);
    Page::new(Section::Updates, Group::Flux, tr("Updates"), icon, body)
        .lead("")
        .params(|_, _, cx| update_settings::params(cx))
        .extras(|_, _, _| {
            vec![
                Extra::new(update_settings::STATE, tr("Check for updates"))
                    .hint(format!("Flux {}", flux_update::current_version()))
                    .words(tr("ota new version")),
            ]
        })
        .badge(|cx| {
            let updates = updates::updates(cx)?;
            updates.read(cx).status().calls().then_some(Badge::Call)
        })
}
