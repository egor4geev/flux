//! The header of an island's window: its title, the plugin's buttons, "hide" — as the headers of
//! Flux's own islands.

use flux_plugin::api::ui::{ElementKind, Look};
use gpui::prelude::*;
use gpui::{Context, FontWeight, IntoElement, Window, div, px};

use crate::base::actions::Hide;
use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::theme::Theme;
use crate::i18n::tr;
use crate::ui::view::{CONTENT_INSET, HeaderTools, Parent, PluginView, ROW_INSET, Walk};

/// The icon of the button that leads back: it stands before the title.
const BACK_ICON: &str = "arrow-left";

impl PluginView {
    pub(in crate::ui::view) fn render_header(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let tools = self.header_tools(window, cx);
        let back = !tools.before.is_empty();
        div()
            .flex_none()
            .h(px(ui::metrics(cx).tab_strip))
            .pl(px(if back { ROW_INSET } else { CONTENT_INSET }))
            .pr(px(ROW_INSET))
            .flex()
            .items_center()
            .gap_0p5()
            .children(tools.before)
            .child(
                div()
                    .min_w_0()
                    .flex_shrink()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title.clone()),
            )
            .children(tools.beside)
            .child(div().flex_1())
            .children(tools.after)
            .child(
                ui::icon_button("plugin-view-hide", IconName::Minus, ui)
                    .tooltip(ui::tooltip(
                        tr("Hide"),
                        ui::shortcut_in(&Hide, &self.focus_handle, window, cx),
                    ))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(Hide), cx)),
            )
    }

    /// The plugin's buttons for the header of its window ([`header_toolbar`]).
    ///
    /// [`header_toolbar`]: crate::model::view::header_toolbar
    pub(crate) fn header_tools(&self, window: &mut Window, cx: &mut Context<Self>) -> HeaderTools {
        let mut tools = HeaderTools::default();
        let (Some(view), Some(toolbar)) = (&self.view, self.header) else {
            return tools;
        };
        let mut walk = Walk::new(&view.elements);
        for (place, &child) in view.elements[toolbar].children.iter().enumerate() {
            let index = child as usize;
            let part = match view.elements.get(index).map(|element| &element.kind) {
                Some(ElementKind::Button(spec))
                    if place == 0 && spec.icon.as_deref() == Some(BACK_ICON) =>
                {
                    &mut tools.before
                }
                Some(ElementKind::Button(_)) if self.look(index) == Some(Look::Menu) => {
                    &mut tools.beside
                }
                None | Some(ElementKind::Spacer | ElementKind::Divider) => continue,
                Some(_) => &mut tools.after,
            };
            part.push(self.render_element(&mut walk, index, Parent::Row, window, cx));
        }
        tools
    }

    /// The element stands in the window's header, over the content.
    pub(in crate::ui::view) fn in_header(&self, id: &str) -> bool {
        let (Some(view), Some(toolbar)) = (&self.view, self.header) else {
            return false;
        };
        view.elements[toolbar]
            .children
            .iter()
            .filter_map(|&child| view.elements.get(child as usize))
            .any(|element| element.id == id)
    }
}
