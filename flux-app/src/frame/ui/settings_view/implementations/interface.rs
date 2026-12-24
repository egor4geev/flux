//! Settings → Interface: the scale, the density, the fonts, the look of the panels, the file icons.

use gpui::prelude::*;

use crate::base::icons::IconName;
use crate::frame::appearance_settings::{AppearancePage, Page as AppearanceKind};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::View {
        make: |_, _, window, cx| {
            cx.new(|cx| AppearancePage::new(AppearanceKind::Interface, window, cx))
                .into()
        },
        shown: |_, _, _| {},
    };
    let icon = PageIcon::Named(IconName::LayoutEditor);
    Page::new(
        Section::Interface,
        Group::Basics,
        tr("Interface"),
        icon,
        body,
    )
}

/// Until the file icons are a part of [`page`].
pub(super) fn file_icons_page() -> Page {
    let body = Body::View {
        make: |_, _, window, cx| {
            cx.new(|cx| AppearancePage::new(AppearanceKind::FileIcons, window, cx))
                .into()
        },
        shown: |_, _, _| {},
    };
    let icon = PageIcon::Named(IconName::File);
    Page::new(
        Section::FileIcons,
        Group::Basics,
        tr("File Icons"),
        icon,
        body,
    )
    .parent(Section::Interface)
}
