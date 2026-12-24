//! Settings → Panels: what a project opens with, the tools' places, the status bar ([`PanelsView`]).

use gpui::prelude::*;

use crate::base::icons::IconName;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_look::{PanelsView, panels_params};
use crate::frame::ui::settings_view::implementations::pages::view_as;
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::View {
        make: |view, _, _, cx| {
            let plugins = view.plugins.clone();
            cx.new(|cx| PanelsView::new(plugins, cx)).into()
        },
        shown: |view, shown, cx| {
            if !shown && let Some(page) = view_as::<PanelsView>(view) {
                page.update(cx, |page, cx| page.left(cx));
            }
        },
    };
    let icon = PageIcon::Named(IconName::Sidebar);
    Page::new(Section::Panels, Group::Basics, tr("Panels"), icon, body)
        .lead(tr(
            "Drag the icons between the edges of the window and the trays. A click opens the menu of places.",
        ))
        .wide()
        .params(|view, _, cx| panels_params(view.plugins.read(cx), cx))
}
