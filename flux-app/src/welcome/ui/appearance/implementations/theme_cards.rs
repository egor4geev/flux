use std::collections::HashSet;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, SharedString, Stateful, Window, div, px,
};

use crate::base::icons::{IconName, icon};
use crate::base::notifications::{Progress, progress_bar};
use crate::base::theme::{self, Appearance, NATIVE_DARK, NATIVE_LIGHT, Theme, UiColors};
use crate::base::{components as ui, settings};
use crate::frame::appearance_settings::theme_preview;
use crate::i18n::{lang_code, tr};
use crate::plugins::catalog;
use crate::welcome::ui::appearance::{
    Card, CatalogThemes, Source, catalog_theme_plugins, choose, install_and_choose,
};
use crate::welcome::ui::guide::WelcomeGuide;

/// A theme card: as wide as six fit in a row of the slide.
const CARD_WIDTH: f32 = 140.;

/// The room between the dark and the light themes.
const GROUP_GAP: f32 = 18.;

// --- Themes ---

pub(in crate::welcome::ui::appearance) fn themes_section(
    window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) -> Div {
    let ui = Theme::ui(cx);
    let appearance = settings::appearance(cx);
    let sync = appearance.sync_with_os;
    let cards = cards(cx);
    let shown = Theme::get(cx).name.clone();
    // With Sync with OS, the dark and the light choice are marked, each falling back to the
    // default of its appearance when its theme is gone, as `theme::chosen` does.
    let choice = |of: Appearance, setting: Option<&str>, default: &str| {
        let name = setting.unwrap_or(default);
        let known = cards.iter().any(|card| {
            card.name.as_ref() == name
                && card.appearance == of
                && matches!(card.source, Source::Installed(_))
        });
        SharedString::from(if known { name } else { default }.to_string())
    };
    let dark = choice(
        Appearance::Dark,
        appearance.dark_theme.as_deref(),
        NATIVE_DARK,
    );
    let light = choice(
        Appearance::Light,
        appearance.light_theme.as_deref(),
        NATIVE_LIGHT,
    );
    let groups = [Appearance::Dark, Appearance::Light].map(|group| {
        let marked = match (sync, group) {
            (false, _) => shown.clone(),
            (true, Appearance::Dark) => dark.clone(),
            (true, Appearance::Light) => light.clone(),
        };
        div().flex().gap(px(10.)).children(
            cards
                .iter()
                .enumerate()
                .filter(|(_, card)| card.appearance == group)
                .map(|(index, card)| {
                    let selected = card.name == marked;
                    theme_card(index, card, selected, sync, window, cx).into_any_element()
                }),
        )
    });
    let system = theme::system_appearance(cx);
    let caption = sync.then(|| match system {
        Appearance::Dark => tr("macOS is dark now: Flux shows the dark theme."),
        Appearance::Light => tr("macOS is light now: Flux shows the light theme."),
    });
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(ui::section_label(tr("Theme"), ui))
                .children(caption.map(|caption| {
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(caption)
                }))
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM + 0.5))
                        .text_color(ui.text_muted)
                        .child(tr("Sync with OS")),
                )
                .child(
                    ui::switch("welcome-sync-with-os", sync, ui).on_click(cx.listener(
                        move |_, _: &ClickEvent, _, cx| {
                            theme::set_sync_with_os(!sync, cx);
                            cx.notify();
                        },
                    )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x(px(GROUP_GAP))
                .gap_y(px(10.))
                .children(groups),
        )
}

/// The installed themes, then the catalog's ones not installed, the dark ones first.
fn cards(cx: &mut Context<WelcomeGuide>) -> Vec<Card> {
    let installed = theme::available(cx);
    let installed_plugins: HashSet<SharedString> = installed
        .iter()
        .filter_map(|info| info.plugin.clone())
        .collect();
    let mut cards: Vec<Card> = installed
        .iter()
        .map(|info| Card {
            name: info.name.clone(),
            appearance: info.appearance,
            source: Source::Installed(info.plugin.clone()),
            preview: theme::by_name(&info.name, cx),
        })
        .collect();
    let catalog = catalog_theme_plugins(cx);
    let previews = cx.try_global::<CatalogThemes>();
    for entry in catalog {
        if installed_plugins.contains(entry.id.as_str()) {
            continue;
        }
        let entry = Arc::new(entry);
        for spec in &entry.themes {
            if cards.iter().any(|card| card.name.as_ref() == spec.name) {
                continue;
            }
            let appearance = if spec.appearance == "light" {
                Appearance::Light
            } else {
                Appearance::Dark
            };
            let preview = previews
                .and_then(|previews| previews.themes.get(&entry.id))
                .and_then(|themes| themes.iter().find(|theme| theme.name.as_ref() == spec.name))
                .cloned();
            cards.push(Card {
                name: spec.name.clone().into(),
                appearance,
                source: Source::Catalog(entry.clone()),
                preview,
            });
        }
    }
    // Flux's own first in each group, then the installed plugins' ones, then the catalog's.
    let rank = |card: &Card| match &card.source {
        Source::Installed(None) => 0,
        Source::Installed(Some(_)) => 1,
        Source::Catalog(_) => 2,
    };
    cards.sort_by_key(|card| (card.appearance != Appearance::Dark, rank(card)));
    cards
}

/// A theme's card: the small window in its colors, its name, where it comes from; the chosen one
/// has the accent border and a check.
fn theme_card(
    index: usize,
    card: &Card,
    selected: bool,
    sync: bool,
    window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) -> Stateful<Div> {
    let ui = Theme::ui(cx);
    let preview = card
        .preview
        .clone()
        .unwrap_or_else(|| Theme::base(card.appearance));
    let progress = match &card.source {
        Source::Catalog(entry) => catalog::progress(&entry.id, cx),
        Source::Installed(_) => None,
    };
    let failed = match &card.source {
        Source::Catalog(entry) => cx
            .try_global::<CatalogThemes>()
            .and_then(|previews| previews.failed.get(&entry.id).cloned()),
        Source::Installed(_) => None,
    };
    // Where it comes from; a catalog theme says so with a mark, and its install's progress or
    // failure takes the line.
    let origin: AnyElement = match (&card.source, &progress, &failed) {
        (_, Some(progress), _) => origin_text(
            if progress.installing() {
                tr("Installing…").into()
            } else {
                progress.label().into()
            },
            ui.dim,
        ),
        (_, None, Some(_)) => {
            origin_text(tr("Couldn't install: click to try again").into(), ui.error)
        }
        (Source::Installed(plugin), ..) => origin_text(origin_name(plugin.as_ref(), cx), ui.dim),
        (Source::Catalog(_), ..) => catalog_badge(ui).into_any_element(),
    };
    let glyph = match card.appearance {
        Appearance::Dark => IconName::Moon,
        Appearance::Light => IconName::Sun,
    };
    let trailing: AnyElement = if selected {
        icon(IconName::Check, ui.accent_text)
            .size(px(14.))
            .into_any_element()
    } else {
        icon(glyph, ui.dim).size(px(13.)).into_any_element()
    };
    let name = card.name.clone();
    let appearance = card.appearance;
    let source = card.source.clone();
    let window_handle = window.window_handle();
    div()
        .id(("welcome-theme", index))
        .flex_none()
        .w(px(CARD_WIDTH))
        .flex()
        .flex_col()
        .gap_1p5()
        .p_1p5()
        .rounded(px(ui::RADIUS_LG))
        .border_2()
        .border_color(if selected {
            ui.accent
        } else {
            ui.island_border
        })
        .when(selected, |card| card.bg(UiColors::tint(ui.accent, 0.06)))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            match &source {
                Source::Installed(_) => choose(&name, appearance, sync, cx),
                Source::Catalog(entry) => {
                    install_and_choose(entry, name.clone(), appearance, window_handle, cx)
                }
            }
            cx.notify();
        }))
        .child(theme_preview(&preview))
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
                        .gap_1()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ui.foreground)
                                .child(card.name.clone()),
                        )
                        .child(trailing),
                )
                .child(div().flex().child(origin))
                .children(progress.map(|progress| {
                    progress_bar(
                        match progress.fraction() {
                            Some(done) if !progress.installing() => Progress::Fraction(done),
                            _ => Progress::Indeterminate,
                        },
                        ui,
                    )
                })),
        )
}

/// A card's second line: where its theme comes from, or how its install goes.
fn origin_text(text: SharedString, color: gpui::Hsla) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(theme::TEXT_XS))
        .text_color(color)
        .child(text)
        .into_any_element()
}

/// The small "Catalog" mark of a theme not installed yet.
fn catalog_badge(ui: UiColors) -> Div {
    div()
        .flex_none()
        .h(px(18.))
        .px_1p5()
        .flex()
        .items_center()
        .gap_1()
        .rounded(px(9.))
        .bg(ui.accent_soft)
        .text_size(px(theme::TEXT_XS))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ui.accent_text)
        .child(icon(IconName::Download, ui.accent_text).size(px(10.)))
        .child(tr("Catalog"))
}

/// Where an installed theme comes from: Flux itself (its bundled plugins), or the name of its
/// plugin in the interface language.
fn origin_name(plugin: Option<&SharedString>, cx: &App) -> SharedString {
    let Some(plugin) = plugin.filter(|plugin| !bundled_ids().contains(plugin.as_ref())) else {
        return tr("Built into Flux").into();
    };
    catalog::peek(cx)
        .and_then(|index| {
            let entry = index.plugin(plugin)?;
            Some(entry.translate(lang_code(), &entry.name).to_string())
        })
        .unwrap_or_else(|| plugin.to_string())
        .into()
}

/// The ids of the plugins compiled into Flux.
fn bundled_ids() -> &'static HashSet<String> {
    static IDS: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| {
        crate::plugins::bundled::plugins()
            .iter()
            .filter_map(|plugin| flux_plugin::registry::load_bundled(plugin).ok())
            .map(|entry| entry.id().to_string())
            .collect()
    })
}
