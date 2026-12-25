//! Settings → Interface: the scale, the density, the fonts, the look of the panels, the file icons
//! ([`InterfaceView`]).

use gpui::prelude::*;
use gpui::{App, Window};

use crate::base::icons::IconName;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_look::{InterfaceView, interface_params};
use crate::frame::ui::settings_view::implementations::pages::view_as;
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::View {
        make: |view, _, _, cx| {
            let (settings, plugins) = (cx.weak_entity(), view.plugins.clone());
            let more_icons = move |window: &mut Window, cx: &mut App| {
                settings
                    .update(cx, |view, cx| {
                        view.go(Section::Plugins, Some("catalog:icons".into()), window, cx)
                    })
                    .ok();
            };
            cx.new(|cx| InterfaceView::new(more_icons, plugins, cx))
                .into()
        },
        shown: |view, shown, cx| {
            if !shown && let Some(page) = view_as::<InterfaceView>(view) {
                page.update(cx, |page, cx| page.left(cx));
            }
        },
    };
    let icon = PageIcon::Named(IconName::LayoutEditor);
    Page::new(
        Section::Interface,
        Group::Basics,
        tr("Interface"),
        icon,
        body,
    )
    .lead("")
    .wide()
    .params(|_, _, cx| interface_params(cx))
}
