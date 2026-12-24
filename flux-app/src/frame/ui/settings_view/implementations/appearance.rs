//! Settings → Appearance: the theme, the accent, the colors of the code.

use gpui::prelude::*;

use crate::base::icons::IconName;
use crate::frame::appearance_settings::{AppearancePage, Page as AppearanceKind};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::View {
        make: |_, _, window, cx| {
            cx.new(|cx| AppearancePage::new(AppearanceKind::Theme, window, cx))
                .into()
        },
        shown: |_, _, _| {},
    };
    let icon = PageIcon::Named(IconName::Palette);
    Page::new(
        Section::Appearance,
        Group::Basics,
        tr("Appearance"),
        icon,
        body,
    )
}
