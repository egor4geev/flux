//! The bar: the query field, the toggles, the match counter.

use gpui::prelude::*;
use gpui::{Action, AnyElement, ClickEvent, Context, FocusHandle, Focusable, Window, div, px};

use crate::base::components::{self as ui, GAP};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::base::{find_bar, motion};
use crate::i18n::tr;
use crate::terminal::ui::search::{Counter, SearchState, Status, close, step, toggle};
use crate::terminal::ui::view::TerminalView;

/// Width limits of the query field: in a narrow split pane the buttons still fit.
const INPUT_MIN_WIDTH: f32 = 120.;

const INPUT_MAX_WIDTH: f32 = 380.;

/// A query error message is no wider than this.
const COUNTER_MAX_WIDTH: f32 = 320.;

/// The bar opening drops this far into its place as it fades in, on this curve (the file's find bar
/// slides on it too).
const BAR_DROP: f32 = 8.;

const BAR_CURVE: motion::Curve = motion::SMOOTH;

fn counter(search: &SearchState) -> Counter {
    match &search.status {
        Status::Idle => Counter::None,
        Status::Error(message) => Counter::Error(message.clone()),
        Status::Found { truncated } => {
            let count = search.matches.len();
            let label = find_bar::counter_label(count, search.active, *truncated).into();
            if count == 0 {
                Counter::Error(label)
            } else {
                Counter::Found(label)
            }
        }
    }
}

/// The bar above the terminal text, while it is open.
pub fn render_bar(
    view: &mut TerminalView,
    window: &mut Window,
    cx: &mut Context<TerminalView>,
) -> Option<AnyElement> {
    if !view.search.is_open() {
        return None;
    }
    let query = view.search.query.clone()?;
    let ui = Theme::ui(cx);
    // Tooltips show the keys as if focus were in the field: they are right in the terminal, too.
    let focus = query.focus_handle(cx);
    let tip = |label: &'static str, action: &dyn Action, focus: &FocusHandle| {
        ui::tooltip(label, ui::shortcut_in(action, focus, window, cx))
    };
    let counter = match counter(&view.search) {
        Counter::None => None,
        Counter::Found(label) => Some(ui::badge(label, ui.accent_text).into_any_element()),
        Counter::Error(message) => Some(
            div()
                .flex_none()
                .max_w(px(COUNTER_MAX_WIDTH))
                .flex()
                .items_center()
                .gap_1()
                .text_color(ui.error)
                .child(icon(IconName::Warning, ui.error).size(px(13.)))
                .child(div().min_w_0().truncate().child(message))
                .into_any_element(),
        ),
    };
    let search = &view.search;
    let row = div()
        .flex()
        .items_center()
        .gap_1p5()
        .child(
            div()
                .flex_1()
                .min_w(px(INPUT_MIN_WIDTH))
                .max_w(px(INPUT_MAX_WIDTH))
                .child(query),
        )
        .child(
            ui::toggle_button(
                "terminal-search-case",
                IconName::CaseSensitive,
                search.case_sensitive,
                ui,
            )
            .tooltip(tip(
                tr("Match Case"),
                &find_bar::ToggleCaseSensitive,
                &focus,
            ))
            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                toggle(view, |search| &mut search.case_sensitive, cx)
            })),
        )
        .child(
            ui::toggle_button(
                "terminal-search-word",
                IconName::WholeWord,
                search.whole_word,
                ui,
            )
            .tooltip(tip(tr("Whole Word"), &find_bar::ToggleWholeWord, &focus))
            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                toggle(view, |search| &mut search.whole_word, cx)
            })),
        )
        .child(
            ui::toggle_button("terminal-search-regex", IconName::Regex, search.regex, ui)
                .tooltip(tip(
                    tr("Regular Expression"),
                    &find_bar::ToggleRegex,
                    &focus,
                ))
                .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                    toggle(view, |search| &mut search.regex, cx)
                })),
        )
        .child(div().flex_none().w(px(2.)))
        .children(counter)
        .child(
            ui::icon_button("terminal-search-above", IconName::ArrowUp, ui)
                .tooltip(tip(tr("Match Above"), &find_bar::SelectNextMatch, &focus))
                .on_click(cx.listener(|view, _: &ClickEvent, _, cx| step(view, true, cx))),
        )
        .child(
            ui::icon_button("terminal-search-below", IconName::ArrowDown, ui)
                .tooltip(tip(
                    tr("Match Below"),
                    &find_bar::SelectPreviousMatch,
                    &focus,
                ))
                .on_click(cx.listener(|view, _: &ClickEvent, _, cx| step(view, false, cx))),
        )
        .child(div().flex_1())
        .child(
            ui::icon_button("terminal-search-close", IconName::Close, ui)
                .tooltip(tip(tr("Close"), &find_bar::Dismiss, &focus))
                .on_click(cx.listener(|view, _: &ClickEvent, window, cx| close(view, window, cx))),
        );

    let bar = div()
        .key_context("FindBar")
        .relative()
        .flex_none()
        .flex()
        .flex_col()
        .px_2()
        .py_2()
        .font_family(theme::UI_FONT)
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.foreground)
        // ↵ goes up, to older output: see the module notes.
        .on_action(cx.listener(|view, _: &find_bar::SelectNextMatch, _, cx| step(view, true, cx)))
        .on_action(
            cx.listener(|view, _: &find_bar::SelectPreviousMatch, _, cx| step(view, false, cx)),
        )
        .on_action(cx.listener(|view, _: &find_bar::Dismiss, window, cx| close(view, window, cx)))
        .on_action(
            cx.listener(|view, _: &find_bar::ToggleCaseSensitive, _, cx| {
                toggle(view, |search| &mut search.case_sensitive, cx)
            }),
        )
        .on_action(cx.listener(|view, _: &find_bar::ToggleWholeWord, _, cx| {
            toggle(view, |search| &mut search.whole_word, cx)
        }))
        .on_action(cx.listener(|view, _: &find_bar::ToggleRegex, _, cx| {
            toggle(view, |search| &mut search.regex, cx)
        }))
        // ⌥↵ (select all matches) and ⇥ (next field) have nothing to do in a one-field bar on
        // a terminal; caught here, they don't reach the program.
        .on_action(cx.listener(|_, _: &find_bar::SelectAllMatches, _, _| {}))
        .on_action(cx.listener(|_, _: &find_bar::FocusNextField, _, _| {}))
        .child(row)
        // The divider under the bar runs from edge to edge of the pane, inset like the file's.
        .child(
            div()
                .absolute()
                .left(px(GAP))
                .right(px(GAP))
                .bottom_0()
                .h(px(1.))
                .bg(ui.divider),
        );
    // Opening, the bar takes its room at once (the grid gives up its rows once) and takes keys from
    // its first frame; only its drawing drops into place within that room as it fades in.
    let shown = view
        .search
        .opened
        .map_or(1., |since| motion::animate(since, BAR_CURVE, window));
    if shown >= 1. {
        return Some(bar.into_any_element());
    }
    let bar = motion::Appear::slide(0., -BAR_DROP)
        .curve(BAR_CURVE)
        .style(bar, shown);
    Some(
        div()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(bar)
            .into_any_element(),
    )
}
