//! Settings → Landscape: the scene, the time of day, the motion ([`LandscapeView`]).

use gpui::prelude::*;

use crate::base::icons::IconName;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_look::{LandscapeView, landscape_params};
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::View {
        make: |_, _, _, cx| cx.new(LandscapeView::new).into(),
        shown: |_, _, _| {},
    };
    let icon = PageIcon::Named(IconName::Image);
    Page::new(
        Section::Landscape,
        Group::Basics,
        tr("Landscape"),
        icon,
        body,
    )
    .lead("")
    .wide()
    .params(|_, _, cx| landscape_params(cx))
}
