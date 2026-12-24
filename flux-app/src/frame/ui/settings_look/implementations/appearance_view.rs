use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, IntoElement, Render, SharedString, Window, div,
    px,
};

use crate::base::components as ui;
use crate::base::contributions::Contributions;
use crate::base::icons::IconName;
use crate::base::landscape::LandscapeCards;
use crate::base::params::{Param, ParamList, Section, column, link, place, reset_button};
use crate::base::settings::Accent;
use crate::base::theme::{self, Theme};
use crate::frame::ui::settings_look::implementations::accent::{
    own_color, sample, swatches, typed_color,
};
use crate::frame::ui::settings_look::implementations::appearance_params::SCHEME;
use crate::frame::ui::settings_look::{AppearanceView, appearance_params, miniature};
use crate::i18n::tr;
use crate::plugins::PluginStore;

impl AppearanceView {
    pub(in crate::frame::ui) fn new(
        more_themes: impl Fn(&mut Window, &mut App) + 'static,
        to_own_color: impl Fn(&mut Window, &mut App) + 'static,
        plugins: Entity<PluginStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let pictures = cx.new(LandscapeCards::new);
        let subscriptions = vec![
            // Themes come and go with their plugins; the tools of the strips too.
            cx.observe_global::<Contributions>(|_, cx| cx.notify()),
            cx.observe_global::<Theme>(|_, cx| cx.notify()),
            cx.observe(&plugins, |_, _, cx| cx.notify()),
            cx.observe(&pictures, |_, _, cx| cx.notify()),
            // The mouse may leave with another window over this one: no one says it left the card.
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.try_theme(None, cx);
                }
            }),
        ];
        Self {
            more_themes: Rc::new(more_themes),
            to_own_color: Rc::new(to_own_color),
            plugins,
            pictures,
            tried: None,
            own_color: false,
            _subscriptions: subscriptions,
        }
    }

    /// Shows the theme over the whole window, or the chosen one again.
    pub(in crate::frame::ui::settings_look) fn try_theme(
        &mut self,
        theme: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        if self.tried == theme {
            return;
        }
        theme::preview(theme.as_ref().map(AsRef::as_ref), cx);
        self.tried = theme;
    }

    /// The page went out of sight: nothing is tried any more.
    pub(in crate::frame::ui) fn left(&mut self, cx: &mut Context<Self>) {
        self.try_theme(None, cx);
    }

    /// The section with the schemes. While the mode is the system's, `param` is none: the cards choose
    /// one of the two above.
    fn render_scheme(
        &self,
        param: Option<Param>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let more_themes = self.more_themes.clone();
        let more = link("more-themes", tr("Other themes"), ui).on_click(move |_, window, cx| {
            more_themes(window, cx);
        });
        let reset = param
            .filter(Param::changed)
            .map(|param| div().my(px(-4.)).child(reset_button(&param, ui)));
        let section = Section::new(tr("Color scheme"));
        let section = match reset {
            Some(reset) => section.side(reset),
            None => section,
        };
        section.side(more).child(
            div()
                .relative()
                .child(place(SCHEME))
                .child(self.render_schemes(window, cx)),
        )
    }

    fn render_accent(&self, param: &Param, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let open = self.own_color;
        let pencil = ui::toggle_button("own-color", IconName::Pencil, open, ui)
            .size(px(24.))
            .tooltip(ui::tooltip(tr("Color of your own"), None))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.own_color = !this.own_color;
                if this.own_color {
                    // The field takes the keyboard. Settings may ask this page about something on
                    // the way: after its update.
                    let to_own_color = this.to_own_color.clone();
                    window.defer(cx, move |window, cx| to_own_color(window, cx));
                }
                cx.notify();
            }));
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(swatches(param, cx))
            .child(pencil)
            .into_any_element()
    }
}

impl Render for AppearanceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let params = appearance_params(cx);
        let (first, rest): (Vec<Param>, Vec<Param>) = params
            .into_iter()
            .partition(|param| param.heading == tr("Mode"));
        let (scheme, rest): (Vec<Param>, Vec<Param>) =
            rest.into_iter().partition(|param| param.id == SCHEME);
        let accent = rest.iter().find(|param| param.id == "appearance.accent");
        let swatches = accent.map(|param| self.render_accent(param, cx));
        let mut colors = ParamList::new(rest);
        if let Some(swatches) = swatches {
            colors = colors.own("appearance.accent", swatches);
        }
        if self.own_color {
            let param = own_color(cx);
            let color = param.value.as_str().and_then(typed_color);
            colors = colors.after(
                "appearance.accent",
                crate::base::params::ParamRow::new(param),
            );
            if let Some(Accent::Color(color)) = color {
                colors = colors.after(
                    "appearance.accent",
                    crate::base::params::Line::new(tr("How it looks"))
                        .hint(tr("The color itself, then its shade in this scheme."))
                        .control(
                            div()
                                .flex()
                                .gap_2()
                                .child(sample(gpui::rgb(color).into(), 20.))
                                .child(sample(Theme::ui(cx).accent, 20.)),
                        ),
                );
            }
        }
        let scheme = self.render_scheme(scheme.into_iter().next(), window, cx);
        column()
            .child(miniature(self.plugins.read(cx), window, cx))
            .child(ParamList::new(first))
            .child(scheme)
            .child(colors)
    }
}
