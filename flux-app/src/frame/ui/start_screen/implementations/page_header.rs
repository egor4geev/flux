//! The start page's own title bar: the version in the middle; on the right What's New, the light or
//! dark theme, the settings. The system's window buttons stay where they are in any title bar.

use gpui::prelude::*;
use gpui::{Action, Context, Div, FontWeight, Hsla, Stateful, Window, div, px};

use crate::base::api::Appearance;
use crate::base::components::{self as ui, TITLE_BAR_HEIGHT};
use crate::base::icons::{IconName, icon};
use crate::base::keymap::KeyOs;
use crate::base::landscape::landscape_sky;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::settings_view;
use crate::frame::title_bar;
use crate::frame::ui::start_screen::{StartPage, StartPageEvent};
use crate::i18n::tr;
use crate::{welcome, workspace};

/// In a narrower window What's New is only its icon.
const ROOM_FOR_LABELS: f32 = 735.;

/// The least difference in lightness between the header's text and the sky.
const READABLE: f32 = 0.3;

/// The interface's colors for the header over `sky`: a night sky under a light theme is dark, and
/// dark text would be lost on it.
fn over_sky(ui: UiColors, sky: Hsla) -> UiColors {
    let gap = |text: Hsla| (text.l - sky.l).abs();
    if gap(ui.text_soft) >= READABLE {
        return ui;
    }
    let text = if sky.l < 0.5 {
        gpui::white()
    } else {
        gpui::black()
    };
    UiColors {
        foreground: text,
        text_soft: text.opacity(0.86),
        text_muted: text.opacity(0.72),
        hover: text.opacity(0.12),
        pressed: text.opacity(0.18),
        divider: text.opacity(0.24),
        ..ui
    }
}

/// What's New: its icon and, where there is room, its name.
fn whats_new(wide: bool, ui: UiColors) -> Stateful<Div> {
    div()
        .id("start-news")
        .flex_none()
        .flex()
        .items_center()
        .gap_1p5()
        .h(px(ui::ICON_BUTTON_SIZE))
        .px_2()
        .rounded(px(ui::RADIUS_MD))
        .text_size(px(12.5))
        .text_color(ui.text_soft)
        .hover(|style| style.bg(ui.hover))
        .active(|style| style.bg(ui.pressed))
        .child(icon(IconName::Sparkle, ui.text_soft).size(px(15.)))
        .when(wide, |news| news.child(tr("What's New")))
        .when(!wide, |news| {
            news.tooltip(ui::tooltip(tr("What's New"), None))
        })
        .on_click(|_, window, cx| window.dispatch_action(Box::new(welcome::ShowWhatsNew), cx))
}

impl StartPage {
    pub(super) fn render_header(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let sky = landscape_sky(cx);
        let ui = over_sky(Theme::ui(cx), sky);
        let dark = Theme::get(cx).appearance == Appearance::Dark;
        let os = title_bar::os();
        let fullscreen = window.is_fullscreen();
        let wide = f32::from(window.viewport_size().width) > ROOM_FOR_LABELS;
        let button = |id: &'static str,
                      name: IconName,
                      label: &'static str,
                      does: Box<dyn Action>| {
            let keys = ui::shortcut_for(does.as_ref(), cx);
            title_bar::clickable(
                os,
                ui::icon_button(id, name, ui)
                    .tooltip(ui::tooltip(label, keys))
                    .on_click(move |_, window, cx| window.dispatch_action(does.boxed_clone(), cx)),
            )
        };
        let menu = (os == KeyOs::Windows).then(|| {
            button(
                "start-menu",
                IconName::Menu,
                tr("Main Menu"),
                Box::new(workspace::ShowMainMenu),
            )
        });
        let back = self.over_window.then(|| {
            title_bar::clickable(
                os,
                ui::icon_button("start-back", IconName::ArrowLeft, ui)
                    .tooltip(ui::tooltip(tr("Back to the Project"), Some("esc".into())))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(StartPageEvent::Leave))),
            )
        });
        let news = title_bar::clickable(os, whats_new(wide, ui));
        let window_buttons = title_bar::render_window_buttons(
            title_bar::window_buttons(os, fullscreen, true, window.is_maximized()),
            ui,
        );
        let title = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(theme::TEXT_SM))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ui.text_soft)
            .child(format!("Flux {}", env!("CARGO_PKG_VERSION")));
        let bar = div()
            .id("start-title-bar")
            .relative()
            .flex_none()
            .h(px(TITLE_BAR_HEIGHT))
            .pl(px(title_bar::leading(os, fullscreen)))
            .pr(px(title_bar::trailing(os, fullscreen)))
            .bg(sky)
            .flex()
            .items_center()
            .gap_1()
            .when(title_bar::handles_double_click(os), |bar| {
                bar.on_click(|event, window, _| {
                    if event.click_count() == 2 {
                        window.titlebar_double_click();
                    }
                })
            });
        title_bar::caption(os, bar)
            .child(title)
            .children(menu)
            .children(back)
            .child(div().flex_1())
            .child(news)
            .child(div().flex_none().mx_1().w(px(1.)).h(px(15.)).bg(ui.divider))
            .child(button(
                "start-theme",
                if dark { IconName::Sun } else { IconName::Moon },
                tr("Light or Dark Theme"),
                Box::new(workspace::ToggleAppearance),
            ))
            .child(button(
                "start-settings",
                IconName::Settings,
                tr("Settings"),
                Box::new(settings_view::Toggle),
            ))
            .children(window_buttons)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{black, hsla, white};

    #[test]
    fn the_header_is_readable_over_a_night_sky_in_a_light_theme() {
        let light = UiColors {
            text_soft: black().opacity(0.7),
            ..Theme::flux_day().ui
        };
        let night = hsla(0.63, 0.5, 0.18, 1.);
        assert!(over_sky(light, night).text_soft.l > 0.9);
        assert_eq!(over_sky(light, white()), light);
    }
}
