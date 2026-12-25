//! Settings → Appearance: the mode, the color scheme, the accent, the colors of the code
//! ([`AppearanceView`]).

use gpui::prelude::*;
use gpui::{App, Window};

use crate::base::icons::IconName;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_look::{
    AppearanceView, OWN_COLOR, appearance_extras, appearance_params,
};
use crate::frame::ui::settings_view::implementations::pages::view_as;
use crate::frame::ui::settings_view::{Body, Page, PageIcon};
use crate::i18n::tr;

pub(super) fn page() -> Page {
    let body = Body::View {
        make: |view, _, window, cx| {
            let (settings, plugins) = (cx.weak_entity(), view.plugins.clone());
            let more_themes = move |window: &mut Window, cx: &mut App| {
                settings
                    .update(cx, |view, cx| {
                        view.go(Section::Plugins, Some("catalog:themes".into()), window, cx)
                    })
                    .ok();
            };
            let settings = cx.weak_entity();
            let to_own_color = move |window: &mut Window, cx: &mut App| {
                settings
                    .update(cx, |view, cx| {
                        view.go(Section::Appearance, Some(OWN_COLOR.into()), window, cx)
                    })
                    .ok();
            };
            cx.new(|cx| AppearanceView::new(more_themes, to_own_color, plugins, window, cx))
                .into()
        },
        // A scheme tried under the mouse goes with the page.
        shown: |view, shown, cx| {
            if !shown && let Some(page) = view_as::<AppearanceView>(view) {
                page.update(cx, |page, cx| page.left(cx));
            }
        },
    };
    let icon = PageIcon::Named(IconName::Palette);
    Page::new(
        Section::Appearance,
        Group::Basics,
        tr("Appearance"),
        icon,
        body,
    )
    .lead("")
    .wide()
    .params(|_, _, cx| appearance_params(cx))
    .extras(|_, _, cx| appearance_extras(cx))
}
