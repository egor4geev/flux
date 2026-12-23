//! The whole page: its title bar, and under it, scrolling together, the mountains, the logo, the
//! card and the lists.

use gpui::prelude::*;
use gpui::{Context, FontWeight, Render, Window, div, px};

use crate::base::components as ui;
use crate::base::context_menu::ContextMenu;
use crate::base::icons::{IconName, icon};
use crate::base::landscape::{Surface, landscape};
use crate::base::motion;
use crate::base::theme::Theme;
use crate::frame::settings_view;
use crate::frame::ui::start_screen::StartPage;
use crate::i18n::tr;

const WIDTH: f32 = 750.;

/// The distances down the page for a window this high: to the logo, from it to the card, from the
/// card to the lists.
fn distances(height: f32) -> (f32, f32, f32) {
    let lists = (height * 0.05).clamp(24., 54.);
    if height <= 650. {
        (56., 20., 22.)
    } else if height <= 780. {
        (height * 0.115, 23., 26.)
    } else if height >= 1050. {
        ((height * 0.2).min(320.), 32., lists)
    } else {
        ((height * 0.17 - 12.).clamp(78., 208.), 32., lists)
    }
}

impl Render for StartPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let viewport = window.viewport_size();
        let (to_logo, to_card, to_lists) = distances(viewport.height.into());
        let margin = if f32::from(viewport.width) < 650. {
            13.
        } else {
            22.
        };
        let logo = div()
            .id("start-logo")
            .flex()
            .items_center()
            .gap_2p5()
            .rounded(px(ui::RADIUS_LG))
            .px_2()
            .child(icon(IconName::Logo, ui.accent).size(px(56.)))
            .child(
                div()
                    .text_size(px(45.))
                    .line_height(px(56.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(ui.foreground)
                    .child("Flux"),
            )
            .active(motion::press)
            .tooltip(ui::tooltip(tr("About Flux"), None))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(settings_view::About), cx));
        let column = div()
            .w_full()
            .max_w(px(WIDTH + 2. * margin))
            .px(px(margin))
            .pt(px(to_logo))
            .pb(px(35.))
            .flex()
            .flex_col()
            .items_center()
            .child(logo)
            .child(div().h(px(to_card)))
            .child(self.render_card(window, cx))
            .child(div().h(px(to_lists)))
            .child(self.render_shelves(window, cx));
        let page = div()
            .id("start-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .children(landscape(Surface::Start, window, cx))
                    .child(column),
            );
        div()
            .key_context("StartPage")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_action(cx.listener(Self::choose_project))
            .on_action(cx.listener(Self::choose_folder))
            .on_action(cx.listener(Self::choose_agent))
            .on_action(cx.listener(Self::choose_mode))
            .on_action(cx.listener(Self::open_in_new_window))
            .on_action(cx.listener(Self::reveal_project))
            .on_action(cx.listener(Self::pin_project))
            .on_action(cx.listener(Self::forget_project))
            .size_full()
            .flex()
            .flex_col()
            .bg(ui.editor)
            .text_color(ui.foreground)
            .child(self.render_header(window, cx))
            .child(page)
            .child(ContextMenu::slot(
                "start-menu-open",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_low_window_keeps_the_card_near_the_top() {
        let (short, ..) = distances(500.);
        let (usual, ..) = distances(820.);
        let (tall, ..) = distances(1400.);
        assert!(short < usual && usual < tall);
        assert!(tall <= 320.);
    }
}
