//! The cards of the color schemes: each is the window in the scheme's own colors with the landscape.

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, Hsla, IntoElement, Render, SharedString, Window, div, px,
};

use crate::base::components as ui;
use crate::base::contributions::Contributions;
use crate::base::icons::{IconName, icon};
use crate::base::landscape::LandscapeCards;
use crate::base::settings::{self, LandscapeScene};
use crate::base::theme::{self, Appearance, Scheme, Theme, UiColors};
use crate::frame::ui::settings_look::implementations::appearance_params::scheme_of;
use crate::frame::ui::settings_look::implementations::choice_cards::tick;
use crate::frame::ui::settings_look::{CARD_RADIUS, SchemeCards, choice_card};
use crate::i18n::tr;

/// The plugin with Native and the old pair of Flux: it is always there.
const OWN_THEMES: &str = "flux.themes";

const PICTURE: f32 = 80.;

/// How much a scheme that can't be chosen now is dimmed, as an unavailable button is.
const UNAVAILABLE: f32 = 0.45;

/// Narrower, the window has two cards in a row.
const NARROW: f32 = 900.;

impl SchemeCards {
    /// The cards of Settings: as many in a row as the window has room for.
    pub(in crate::frame::ui::settings_look) fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let pictures = cx.new(LandscapeCards::new);
        let subscriptions = vec![
            // Themes come and go with their plugins.
            cx.observe_global::<Contributions>(|_, cx| cx.notify()),
            cx.observe_global::<Theme>(|_, cx| cx.notify()),
            cx.observe(&pictures, |_, _, cx| cx.notify()),
            // The mouse may leave with another window over this one: no one says it left the card.
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.try_theme(None, cx);
                }
            }),
        ];
        Self {
            columns: None,
            height: PICTURE,
            pictures,
            tried: None,
            _subscriptions: subscriptions,
        }
    }

    /// The cards of a narrow window: always `columns` in a row, with pictures of this `height`.
    pub(crate) fn small(
        columns: u16,
        height: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            columns: Some(columns),
            height,
            ..Self::new(window, cx)
        }
    }

    /// Shows the theme over the whole window, or the chosen one again.
    fn try_theme(&mut self, theme: Option<SharedString>, cx: &mut Context<Self>) {
        if self.tried == theme {
            return;
        }
        theme::preview(theme.as_ref().map(AsRef::as_ref), cx);
        self.tried = theme;
    }

    /// The cards went out of sight: nothing is tried any more.
    pub(crate) fn left(&mut self, cx: &mut Context<Self>) {
        self.try_theme(None, cx);
    }

    fn scheme_card(
        &self,
        index: usize,
        scheme: &Scheme,
        chosen: bool,
        mode: Appearance,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let own = scheme.theme(mode);
        // Without a theme for the mode shown it is drawn in the one it has, and says so.
        let shown = own
            .or(scheme.light.as_ref())
            .or(scheme.dark.as_ref())
            .and_then(|name| theme::by_name(name, cx))
            .unwrap_or_else(|| Theme::base(mode));
        let only = own.is_none().then(|| match shown.appearance {
            Appearance::Light => tr("Only light"),
            Appearance::Dark => tr("Only dark"),
        });
        // Following the system, a scheme without a theme for its mode can't be the one shown.
        let available = own.is_some() || !settings::appearance(cx).sync_with_os;
        // A plugin that can be turned off: the palettes of Flux besides Native are such too.
        let from_plugin = scheme
            .plugin
            .as_ref()
            .is_some_and(|plugin| plugin.as_ref() != OWN_THEMES);
        let mark = div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1p5()
            .children(only.map(|only| {
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(only)
            }))
            .children(from_plugin.then(|| icon(IconName::Puzzle, ui.text_muted).size(px(13.))))
            .children(chosen.then(|| tick(ui)))
            .into_any_element();
        let picture = self.scheme_picture(&shown, cx);
        let name = scheme.name.clone();
        let card = choice_card(
            ("scheme", index),
            picture,
            self.height,
            name.clone(),
            Some(mark),
            chosen,
            ui,
        );
        if !available {
            return card
                .cursor_default()
                .opacity(UNAVAILABLE)
                .hover(|card| card)
                .tooltip(ui::tooltip(
                    match mode {
                        Appearance::Light => tr("This scheme has no light theme"),
                        Appearance::Dark => tr("This scheme has no dark theme"),
                    },
                    None,
                ))
                .into_any_element();
        }
        let tried = shown.name.clone();
        card.on_hover(cx.listener(move |this, over: &bool, _, cx| {
            if *over {
                this.try_theme(Some(tried.clone()), cx);
            } else if this.tried.as_ref() == Some(&tried) {
                this.try_theme(None, cx);
            }
        }))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.tried = None;
            let schemes = theme::schemes(cx);
            if let Some(scheme) = schemes.iter().find(|scheme| scheme.name == name) {
                theme::select_scheme(scheme, cx);
            }
            cx.notify();
        }))
        .into_any_element()
    }

    /// The window in `theme`'s colors: the strip, a list, the landscape with the message field.
    fn scheme_picture(&self, theme: &Theme, cx: &Context<Self>) -> Div {
        let ui = theme.ui;
        let frame = Hsla { a: 1., ..ui.frame };
        let wanted = settings::landscape(cx);
        let bar = |width: f32, color: Hsla| {
            div()
                .h(px(3.))
                .w(gpui::relative(width))
                .rounded(px(1.5))
                .bg(color)
        };
        let quiet = UiColors::tint(ui.text_muted, 0.6);
        let light = |color: Hsla| div().size(px(4.)).rounded(px(2.)).bg(color);
        let list = div()
            .flex_none()
            .w(px(46.))
            .h_full()
            .p(px(5.))
            .flex()
            .flex_col()
            .gap(px(5.))
            .rounded(px(5.))
            .bg(frame.blend(ui.island))
            .child(bar(0.6, quiet))
            .child(bar(1., ui.accent).h(px(6.)).rounded(px(3.)))
            .child(bar(0.75, quiet))
            .child(bar(0.5, quiet));
        let scene = (wanted.scene != LandscapeScene::Off)
            .then(|| LandscapeCards::picture(&self.pictures, wanted.scene, wanted.time, theme, 5.));
        let page = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded(px(5.))
            .bg(frame.blend(ui.editor))
            .children(scene)
            .child(
                div()
                    .absolute()
                    .left(px(14.))
                    .right(px(14.))
                    .bottom(px(7.))
                    .h(px(9.))
                    .rounded(px(3.))
                    .bg(ui.elevated)
                    .border_1()
                    .border_color(ui.input_border),
            );
        div()
            .size_full()
            .p(px(4.))
            .pt(px(3.))
            .flex()
            .flex_col()
            .gap(px(3.))
            .rounded(px(CARD_RADIUS))
            .bg(frame)
            .child(
                div()
                    .flex_none()
                    .h(px(6.))
                    .px(px(2.))
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .child(light(ui.red))
                    .child(light(ui.amber))
                    .child(light(ui.green)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(4.))
                    .child(list)
                    .child(page),
            )
    }
}

impl Render for SchemeCards {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let schemes = theme::schemes(cx);
        let chosen_theme = theme::chosen(cx);
        // The mode that is chosen: the one a card tries for a moment is another matter.
        let mode = theme::by_name(&chosen_theme, cx)
            .map_or(theme::system_appearance(cx), |theme| theme.appearance);
        let chosen = scheme_of(&schemes, &chosen_theme).map(|scheme| scheme.name.clone());
        let narrow = window.viewport_size().width < px(NARROW);
        let columns = self.columns.unwrap_or(if narrow { 2 } else { 4 });
        let cards: Vec<AnyElement> = schemes
            .iter()
            .enumerate()
            .map(|(index, scheme)| {
                let chosen = Some(&scheme.name) == chosen.as_ref();
                self.scheme_card(index, scheme, chosen, mode, cx)
            })
            .collect();
        div().grid().grid_cols(columns).gap(px(10.)).children(cards)
    }
}
