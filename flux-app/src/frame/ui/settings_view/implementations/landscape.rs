//! Settings → Landscape: the scene, the time of day, the motion.

use gpui::div;
use gpui::prelude::*;

use crate::base::icons::IconName;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::Drawn(|_, _, _, _| div().into_any_element());
    let icon = PageIcon::Named(IconName::Sun);
    Page::new(
        Section::Landscape,
        Group::Basics,
        tr("Landscape"),
        icon,
        body,
    )
}
