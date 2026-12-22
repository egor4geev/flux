use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Hsla, SharedString, Window, div, img, px};

use crate::base::icons::{self, IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, settings};
use crate::i18n::{self, Lang, tr, trf};
use crate::welcome::ui::guide::{BAR_HEIGHT, Slide, Start, WelcomeGuide};
use crate::welcome::ui::whats_new::{Item, Notes};
use crate::workspace::Workspace;

/// Where a version's full release notes are read: the release of its tag.
const RELEASES: &str = "https://github.com/egor4geev/flux/releases/tag/v";

/// The width of the notes' column, centered in the window.
const COLUMN_WIDTH: f32 = 600.;

const LOGO_SIZE: f32 = 48.;

/// An item's tinted icon tile.
const TILE_SIZE: f32 = 40.;

// --- The page ---

/// What's New in the guide's window: the version's items, and a bar of its own at the bottom (the
/// guide's dots and Continue don't belong here).
pub fn render(
    guide: &mut WelcomeGuide,
    _window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let lang = i18n::lang();
    let body = match guide.notes.clone() {
        Some(notes) => {
            let rows: Vec<AnyElement> = notes
                .items
                .iter()
                .enumerate()
                .map(|(index, item)| item_row(index, item, lang, ui, cx).into_any_element())
                .collect();
            div()
                .w_full()
                .max_w(px(COLUMN_WIDTH))
                .flex()
                .flex_col()
                .child(title(&notes, ui))
                .child(div().mt_4().h(px(1.)).bg(ui.divider))
                .children(rows)
                .into_any_element()
        }
        None => div()
            .pt_10()
            .text_color(ui.text_muted)
            .child(tr("There are no notes for this version yet."))
            .into_any_element(),
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .id("whats-new")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .items_center()
                .px_10()
                .pt(px(34.))
                .pb_6()
                .child(body),
        )
        .child(bar(guide.notes.as_ref(), ui, cx))
        .into_any_element()
}

/// The logo, «Update · 15 October 2026» and «What's New in Flux 0.1».
fn title(notes: &Notes, ui: UiColors) -> impl IntoElement {
    let eyebrow = trf("Update · {0}", &[&date_label(&notes.date)]);
    div()
        .flex()
        .items_center()
        .gap_4()
        .child(img(icons::LOGO).flex_none().size(px(LOGO_SIZE)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.accent_text)
                        .child(eyebrow.to_uppercase()),
                )
                .child(
                    div()
                        .text_size(px(26.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(trf("What's New in Flux {0}", &[&notes.short_version()])),
                ),
        )
}

/// An item: its tinted tile, the title and the text, Try It.
fn item_row(
    index: usize,
    item: &Item,
    lang: Lang,
    ui: UiColors,
    cx: &mut Context<WelcomeGuide>,
) -> impl IntoElement {
    let color = shade(&item.color, ui);
    let action = item.action.clone();
    div()
        .py_3()
        .flex()
        .items_start()
        .gap_4()
        .child(
            div()
                .flex_none()
                .size(px(TILE_SIZE))
                .rounded(px(10.))
                .flex()
                .items_center()
                .justify_center()
                .bg(UiColors::tint(color, 0.16))
                .child(icon(item.icon, color).size(px(20.))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(item.title.get(lang).to_string()),
                )
                .child(
                    div()
                        .text_size(px(theme::TEXT_MD))
                        .line_height(px(19.))
                        .text_color(ui.text_muted)
                        .child(item.text.get(lang).to_string()),
                ),
        )
        .children(action.map(|action| {
            ui::text_button(
                SharedString::from(format!("whats-new-try-{index}")),
                tr("Try It"),
                false,
                ui,
            )
            .mt(px(2.))
            .on_click(cx.listener(move |guide, _, window, cx| try_it(&action, guide, window, cx)))
        }))
}

/// The bar at the bottom: the release notes, «Show after updates», Continue.
fn bar(notes: Option<&Notes>, ui: UiColors, cx: &mut Context<WelcomeGuide>) -> impl IntoElement {
    let on = settings::welcome(cx).whats_new;
    let version = notes.map(|notes| notes.version.clone());
    div()
        .flex_none()
        .h(px(BAR_HEIGHT))
        .px_4()
        .flex()
        .items_center()
        .gap_3()
        .border_t_1()
        .border_color(ui.divider)
        .children(version.map(|version| {
            div()
                .id("whats-new-release-notes")
                .h(px(ui::ICON_BUTTON_SIZE))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(ui::RADIUS_SM))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .cursor_pointer()
                .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                .child(icon(IconName::Globe, ui.text_muted).size(px(13.)))
                .child(tr("Release Notes"))
                .on_click(move |_, _, cx| {
                    crate::base::links::open_url(&format!("{RELEASES}{version}"), cx)
                })
        }))
        .child(div().flex_1())
        .child(
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(tr("Show after updates")),
        )
        .child(
            ui::switch("whats-new-show", on, ui).on_click(cx.listener(move |_, _, _, cx| {
                settings::update_welcome(cx, |welcome| welcome.whats_new = !on);
                cx.notify();
            })),
        )
        .child(div().w_1())
        .child(
            ui::primary_button("whats-new-continue", tr("Continue"), true, ui)
                .on_click(|_, window, _| window.remove_window()),
        )
}

/// Try It: the item's action runs in the Flux window in front (a new start window when there is
/// none), and What's New goes. The guide's own action shows the guide right here.
fn try_it(
    action: &str,
    guide: &mut WelcomeGuide,
    window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) {
    if action == "welcome::OpenGuide" {
        guide.go(Start::Slide(Slide::Welcome), window, cx);
        return;
    }
    let Ok(action) = cx.build_action(action, None) else {
        log::warn!("what's new: no action `{action}`");
        return;
    };
    // The window in front: the stack's first Flux window; a scenario's panels aren't in the stack —
    // the one opened last.
    let front = cx
        .window_stack()
        .unwrap_or_default()
        .into_iter()
        .chain(cx.windows().into_iter().rev())
        .find_map(|handle| handle.downcast::<Workspace>());
    window.remove_window();
    // After this update: the guide's window is being updated, another one can't be meanwhile.
    cx.defer(move |cx| {
        let handle = front.or_else(|| crate::workspace::open_startup_windows(None, Vec::new(), cx));
        if let Some(handle) = handle {
            handle
                .update(cx, |_, window, cx| {
                    window.activate_window();
                    window.dispatch_action(action, cx);
                })
                .ok();
        }
    });
}

/// A shade of the theme by its token's name; the accent for a name it doesn't know.
fn shade(name: &str, ui: UiColors) -> Hsla {
    match name {
        "blue" => ui.blue,
        "indigo" => ui.indigo,
        "violet" => ui.violet,
        "pink" => ui.pink,
        "red" => ui.red,
        "orange" => ui.orange,
        "amber" => ui.amber,
        "lime" => ui.lime,
        "green" => ui.green,
        "teal" => ui.teal,
        "cyan" => ui.cyan,
        "claude" => ui.claude,
        "foreground" => ui.foreground,
        _ => ui.accent,
    }
}

/// "2026-10-15" → «15 October 2026» in the interface language; a date it can't read — as it is.
pub(in crate::welcome::ui::whats_new) fn date_label(date: &str) -> String {
    let mut parts = date.split('-').map(|part| part.parse::<u32>().ok());
    let (Some(Some(year)), Some(Some(month)), Some(Some(day))) =
        (parts.next(), parts.next(), parts.next())
    else {
        return date.to_string();
    };
    let template = match month {
        1 => "{0} January {1}",
        2 => "{0} February {1}",
        3 => "{0} March {1}",
        4 => "{0} April {1}",
        5 => "{0} May {1}",
        6 => "{0} June {1}",
        7 => "{0} July {1}",
        8 => "{0} August {1}",
        9 => "{0} September {1}",
        10 => "{0} October {1}",
        11 => "{0} November {1}",
        12 => "{0} December {1}",
        _ => return date.to_string(),
    };
    trf(template, &[&day, &year])
}
