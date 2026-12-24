//! Settings → Diagnostics: the checks of the environment and the facts for a bug report.

use gpui::div;
use gpui::prelude::*;

use crate::base::icons::IconName;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::Drawn(|_, _, _, _| div().into_any_element());
    let icon = PageIcon::Named(IconName::Bulb);
    Page::new(
        Section::Diagnostics,
        Group::Flux,
        tr("Diagnostics"),
        icon,
        body,
    )
}
