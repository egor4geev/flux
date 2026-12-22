use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FocusHandle, Focusable, FontWeight, IntoElement,
    Render, SharedString, Stateful, Window, div, px,
};

use crate::base::contributions::Contributions;
use crate::base::icon_themes::{self, IconThemeInfo};
use crate::base::icons::{FileIcon, IconName, icon};
use crate::base::settings::{self, LanguageChoice, UiStyle};
use crate::base::theme::{self, Appearance, FLUX_DAY, FLUX_NIGHT, Theme, ThemeInfo, UiColors};
use crate::base::{components as ui, ui_scale};
use crate::frame::ui::appearance_settings::{
    AppearancePage, Page, STYLES, card_base, card_check, card_selection, header, marketplace_link,
    plugin_name, sample_icons, scale_step, set_language, style_name, style_preview, switch_row,
    theme_preview,
};
use crate::i18n::{self, Lang, tr, trf};

/// A theme card: the preview window and the name under it.
const CARD_WIDTH: f32 = 200.;

/// A style card: the window drawn small, its name and what it is.
const STYLE_CARD_WIDTH: f32 = 256.;

impl AppearancePage {
    pub fn new(page: Page, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        // A plugin with themes or icons turned on, off, installed: the lists change.
        let subscriptions = vec![cx.observe_global::<Contributions>(|_, cx| cx.notify())];
        Self {
            page,
            focus_handle: cx.focus_handle(),
            scale_steps: Rc::default(),
            _subscriptions: subscriptions,
        }
    }

    /// Shows another page of Appearance.
    pub fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page != page {
            self.page = page;
            cx.notify();
        }
    }

    // --- Theme ---

    fn render_theme(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let appearance = settings::appearance(cx);
        let sync = appearance.sync_with_os;
        let themes = theme::available(cx);
        let shown = Theme::get(cx).name.clone();
        // With Sync with OS, each group marks its own theme; a theme that is gone falls back to
        // the default of its appearance, as `theme::chosen` does. A theme the catalog renamed is
        // marked under its name now, whichever name the settings hold (part 10.7).
        let preferred = |appearance_of: Appearance, setting: Option<&str>, default: &str| {
            let name = setting.unwrap_or(default);
            let known = themes.iter().find(|theme| {
                theme::same_theme(&theme.name, name) && theme.appearance == appearance_of
            });
            match known {
                Some(theme) => theme.name.clone(),
                None => SharedString::from(default.to_string()),
            }
        };
        let dark_choice = preferred(
            Appearance::Dark,
            appearance.dark_theme.as_deref(),
            FLUX_NIGHT,
        );
        let light_choice = preferred(
            Appearance::Light,
            appearance.light_theme.as_deref(),
            FLUX_DAY,
        );
        let system = theme::system_appearance(cx);
        let groups = [Appearance::Dark, Appearance::Light].map(|group| {
            let members: Vec<(usize, &ThemeInfo)> = themes
                .iter()
                .enumerate()
                .filter(|(_, info)| info.appearance == group)
                .collect();
            let marked = match (sync, group) {
                (false, _) => shown.clone(),
                (true, Appearance::Dark) => dark_choice.clone(),
                (true, Appearance::Light) => light_choice.clone(),
            };
            let (label, caption) = match group {
                Appearance::Dark => (tr("Dark themes"), tr("While macOS is dark")),
                Appearance::Light => (tr("Light themes"), tr("While macOS is light")),
            };
            let cards: Vec<AnyElement> = members
                .into_iter()
                .map(|(index, info)| {
                    let selected = info.name == marked;
                    self.theme_card(index, info, selected, sync, window, cx)
                        .into_any_element()
                })
                .collect();
            div()
                .max_w_full()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap_2()
                        .child(ui::section_label(label, ui))
                        .when(sync, |header| {
                            header.child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(if system == group {
                                        ui.accent_text
                                    } else {
                                        ui.dim
                                    })
                                    .child(caption),
                            )
                        }),
                )
                .child(div().flex().flex_wrap().gap_3().children(cards))
        });
        let sync_detail = match (sync, system) {
            (false, _) => tr("Switch between a light and a dark theme together with macOS."),
            (true, Appearance::Dark) => tr("macOS is dark now: Flux shows the dark theme."),
            (true, Appearance::Light) => tr("macOS is light now: Flux shows the light theme."),
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(header(
                tr("Theme"),
                tr(
                    "The colors of the window and of the code. Themes come with plugins: Flux has Flux Night and Flux Day, more are in the Marketplace.",
                ),
                ui,
            ))
            .child(
                switch_row(
                    "sync-with-os",
                    tr("Sync with OS"),
                    sync_detail,
                    sync,
                    ui,
                )
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    theme::set_sync_with_os(!sync, cx);
                    cx.notify();
                })),
            )
            // The dark and the light group side by side while they fit, one under the other
            // when they grow.
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x_6()
                    .gap_y_4()
                    .children(groups),
            )
            .child(marketplace_link(
                "more-themes",
                tr("Get more themes in the Marketplace"),
                ui,
            ))
    }

    /// A theme's card: a small window in the theme's colors, its name, where it comes from.
    fn theme_card(
        &self,
        index: usize,
        info: &ThemeInfo,
        selected: bool,
        sync: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let preview =
            theme::by_name(&info.name, cx).unwrap_or_else(|| Theme::base(info.appearance));
        // Where it comes from: its plugin (unless named as the theme), or Flux itself.
        let source: Option<SharedString> = match &info.plugin {
            Some(plugin) => {
                let name = plugin_name(plugin, window, cx).unwrap_or_else(|| plugin.to_string());
                (name != info.name.as_ref()).then(|| name.into())
            }
            None => Some(tr("Built into Flux").into()),
        };
        let name = info.name.clone();
        let appearance = info.appearance;
        let card = card_base(("theme-card", index), ui)
            .w(px(CARD_WIDTH))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                if sync {
                    theme::select_for(appearance, &name, cx);
                } else {
                    theme::select(&name, cx);
                }
                cx.notify();
            }))
            .child(theme_preview(&preview))
            .child(
                div()
                    .px_1()
                    .pb_0p5()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.foreground)
                                    .child(info.name.clone()),
                            )
                            .children(source.map(|source| {
                                div()
                                    .truncate()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.dim)
                                    .child(source)
                            })),
                    )
                    .child(
                        icon(
                            match info.appearance {
                                Appearance::Dark => IconName::Moon,
                                Appearance::Light => IconName::Sun,
                            },
                            ui.dim,
                        )
                        .size(px(13.)),
                    )
                    .when(selected, |row| {
                        row.child(card_check(("theme-check", index), ui))
                    }),
            );
        card_selection(card, ("theme-card-border", index), selected, ui)
    }

    // --- Interface (part 10.4) ---

    fn render_interface(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let current = ui::style(cx);
        // The window drawn small in the theme's own colors, glass included: the global theme's
        // surfaces are already opaque while Flat is on.
        let shown = Theme::get(cx);
        let theme = theme::by_name(&shown.name, cx).unwrap_or_else(|| shown.clone());
        let cards = STYLES.into_iter().enumerate().map(|(index, style)| {
            let selected = style == current;
            let card = card_base(("style-card", index), ui)
                .w(px(STYLE_CARD_WIDTH))
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    ui::set_style(style, cx);
                    cx.notify();
                }))
                .child(style_preview(&theme, style))
                .child(
                    div()
                        .px_1()
                        .pb_0p5()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(ui.foreground)
                                        .child(style_name(style)),
                                )
                                .when(selected, |row| {
                                    row.child(card_check(("style-check", index), ui))
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.dim)
                                .child(match style {
                                    UiStyle::Islands => tr("Rounded panels on the window’s glass"),
                                    UiStyle::Flat => tr("Panels edge to edge, divided by lines"),
                                }),
                        ),
                );
            card_selection(card, ("style-card-border", index), selected, ui)
        });
        let scale = settings::ui_scale(cx);
        let step = scale_step(scale);
        // The selected step's pill, under the steps; until their places are known (the first
        // frame), the step has a backdrop of its own.
        let pill = self.scale_steps.pill(step, "scale-pill", ui);
        let own_backdrop = pill.is_none();
        let steps = ui_scale::STEPS.iter().enumerate().map(|(index, value)| {
            let value = *value;
            let selected = step == Some(index);
            div()
                .id(("scale-step", index))
                .flex_none()
                .min_w(px(52.))
                .h(px(28.))
                .px_2()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ui::RADIUS_SM))
                .cursor_pointer()
                .text_color(if selected {
                    ui.accent_text
                } else {
                    ui.text_muted
                })
                .when(selected, |chip| chip.font_weight(FontWeight::SEMIBOLD))
                .when(selected && own_backdrop, |chip| chip.bg(ui.list_selected))
                .when(!selected, |chip| {
                    chip.hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                })
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    ui_scale::set(value, cx);
                    cx.notify();
                }))
                .child(self.scale_steps.measure(index))
                .child(ui_scale::label(value))
        });
        // The keys of Zoom In / Zoom Out / Reset, as their commands have them.
        let hints: Vec<(SharedString, &'static str)> = [
            (ui::shortcut_for(&ui_scale::ZoomIn, cx), tr("Zoom In")),
            (ui::shortcut_for(&ui_scale::ZoomOut, cx), tr("Zoom Out")),
            (ui::shortcut_for(&ui_scale::ResetZoom, cx), tr("Reset")),
        ]
        .into_iter()
        .filter_map(|(keys, label)| Some((keys?, label)))
        .collect();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(header(
                tr("Interface"),
                tr("The look of the window and its scale. Both change at once, in every window."),
                ui,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(ui::section_label(tr("Style"), ui))
                    .child(div().flex().flex_wrap().gap_3().children(cards)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_2()
                            .child(ui::section_label(tr("Scale"), ui))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(ui_scale::label(scale)),
                            ),
                    )
                    .child(div().text_color(ui.text_muted).child(tr(
                        "Everything in the window — panels, icons, the code — larger or smaller.",
                    )))
                    // The steps as one segmented control, as wide as they are (they wrap in a
                    // narrow window: at 200 % the page has half the room).
                    .child(
                        div().flex().child(
                            div()
                                .relative()
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .p_1()
                                .rounded(px(ui::RADIUS_MD))
                                .border_1()
                                .border_color(ui.island_border)
                                .child(self.scale_steps.measure_origin())
                                .children(pill)
                                .children(steps),
                        ),
                    )
                    .when(!hints.is_empty(), |section| {
                        section.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_x_4()
                                .gap_y_1()
                                .text_size(px(theme::TEXT_SM))
                                .children(hints.into_iter().map(|(keys, label)| {
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(ui::keys(&keys, ui))
                                        .child(div().text_color(ui.dim).child(label))
                                })),
                        )
                    }),
            )
            .child(self.render_motion(cx))
    }

    /// Animations on or off (2026-10-28, `crate::base::motion`); macOS's "Reduce motion" keeps them off
    /// whatever the switch says, and the row says so.
    fn render_motion(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let on = settings::animations(cx);
        let reduced = crate::base::motion::reduce_motion();
        let detail = if reduced {
            tr("Reduce motion is on in macOS’s Accessibility settings: everything simply appears.")
        } else {
            tr(
                "Popovers grow out of where they were called, panels glide, buttons spring back. Off — everything simply appears.",
            )
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(ui::section_label(tr("Motion"), ui))
            .child(
                switch_row("animations", tr("Animations"), detail, on && !reduced, ui).on_click(
                    cx.listener(move |_, _: &ClickEvent, _, cx| {
                        settings::update_appearance(cx, |appearance| appearance.animations = !on);
                        crate::base::motion::apply(cx);
                        cx.refresh_windows();
                    }),
                ),
            )
    }

    // --- File Icons ---

    fn render_file_icons(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let sets = icon_themes::available();
        let active = icon_themes::active();
        let rows: Vec<AnyElement> = sets
            .iter()
            .enumerate()
            .map(|(index, set)| {
                let selected = active.as_ref() == Some(&set.name);
                self.icon_set_row(index, set, selected, window, cx)
                    .into_any_element()
            })
            .collect();
        let list = if rows.is_empty() {
            div()
                .p_3()
                .rounded(px(ui::RADIUS_MD))
                .border_1()
                .border_color(ui.island_border)
                .text_color(ui.text_muted)
                .child(tr(
                    "No sets of icons: the plugins that bring them are turned off. Files show plain icons.",
                ))
        } else {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .p_1()
                .rounded(px(ui::RADIUS_MD))
                .border_1()
                .border_color(ui.island_border)
                .children(rows)
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(header(
                tr("File Icons"),
                tr(
                    "The icons of files and folders in the project tree, tabs and lists. Sets of icons come with plugins.",
                ),
                ui,
            ))
            .child(list)
            .child(marketplace_link(
                "more-icon-sets",
                tr("Get more icon sets in the Marketplace"),
                ui,
            ))
    }

    fn icon_set_row(
        &self,
        index: usize,
        set: &IconThemeInfo,
        selected: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        // The plugin that brings it, unless it is named as the set.
        let source = plugin_name(&set.plugin, window, cx)
            .unwrap_or_else(|| set.plugin.to_string())
            .to_string();
        let source = (source != set.name.as_ref()).then_some(source);
        let samples = sample_icons(&set.name, &ui);
        let name = set.name.clone();
        div()
            .id(("icon-set", index))
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .rounded(px(ui::RADIUS_MD))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                icon_themes::select(&name, cx);
                cx.notify();
            }))
            .child(ui::radio(("icon-set-radio", index), selected, ui))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(div().truncate().child(set.name.clone()))
                    .children(source.map(|source| {
                        div()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(source)
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(samples.iter().map(FileIcon::render)),
            )
    }

    // --- Language ---

    fn render_language(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let current = settings::appearance(cx).language;
        let system = i18n::lang_name(i18n::system_lang());
        let choices = [
            (
                LanguageChoice::System,
                SharedString::from(tr("System")),
                Some(trf("Now: {0}", &[&system])),
            ),
            (
                LanguageChoice::English,
                i18n::lang_name(Lang::En).into(),
                None,
            ),
            (
                LanguageChoice::Russian,
                i18n::lang_name(Lang::Ru).into(),
                None,
            ),
        ];
        let rows = choices
            .into_iter()
            .enumerate()
            .map(|(index, (choice, title, detail))| {
                let selected = choice == current;
                div()
                    .id(("language-choice", index))
                    .flex()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(px(ui::RADIUS_MD))
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        set_language(choice, cx);
                        cx.notify();
                    }))
                    .child(div().pt(px(2.)).child(ui::radio(
                        ("language-radio", index),
                        selected,
                        ui,
                    )))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(title)
                            .children(detail.map(|detail| {
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(detail)
                            })),
                    )
            });
        let pinned = i18n::override_lang().map(|(value, _)| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_2()
                .rounded(px(ui::RADIUS_MD))
                .bg(UiColors::tint(ui.warning, 0.12))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.foreground)
                .child(icon(IconName::Warning, ui.warning).size(px(14.)))
                .child(div().flex_1().min_w_0().child(trf(
                    "FLUX_LANG={0} sets the language of this run; the choice applies without it.",
                    &[&value],
                )))
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(header(
                tr("Language"),
                tr(
                    "The language of menus, windows and messages. It changes at once; what is already shown, such as notifications, stays as it was.",
                ),
                ui,
            ))
            .children(pinned)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_1()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .children(rows),
            )
    }
}

impl Focusable for AppearancePage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AppearancePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.page {
            Page::Theme => self.render_theme(window, cx),
            Page::Interface => self.render_interface(cx),
            Page::FileIcons => self.render_file_icons(window, cx),
            Page::Language => self.render_language(cx),
        }
    }
}
