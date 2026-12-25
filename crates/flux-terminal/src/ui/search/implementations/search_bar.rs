//! The bar: the query field, the toggles, the match counter.

use gpui::prelude::*;
use gpui::{
    Action, AnyElement, ClickEvent, Context, Div, FocusHandle, Focusable, MouseButton, Stateful,
    Window, div, px,
};

use crate::model::fit::shows_steps;
use crate::ui::search::{Counter, SearchState, Status, close, step, toggle};
use crate::ui::view::TerminalView;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme};
use flux_base::{find_bar, motion};

/// The field with its toggles: this wide when there is room, down to the least that still shows the query.
const FIELD_WIDTH: f32 = 340.;

const FIELD_MIN_WIDTH: f32 = 130.;

/// It gives way this many times faster than a long reason beside it.
const FIELD_SHRINK: f32 = 1000.;

const FIELD_HEIGHT: f32 = 27.;

/// The toggles in the field.
const TOGGLE_WIDTH: f32 = 25.;

const TOGGLE_HEIGHT: f32 = 21.;

/// The arrows and the ✕ beside it.
const BUTTON: f32 = 26.;

/// The count keeps its room, so that the arrows don't jump as it changes.
const COUNTER_WIDTH: f32 = 76.;

/// A count or “No results” is never cut; a reason longer than this may be.
const SHORT_ANSWER: usize = 20;

/// The grid keeps this much of the pane free at its sides.
const GRID_PADDING: f32 = 32.;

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

/// A toggle inside the field.
fn field_toggle(button: Stateful<Div>) -> Stateful<Div> {
    button.w(px(TOGGLE_WIDTH)).h(px(TOGGLE_HEIGHT))
}

/// The query with the toggles that say how it is searched.
fn render_field(
    view: &TerminalView,
    window: &Window,
    cx: &mut Context<TerminalView>,
) -> Option<Div> {
    let query = view.search.query.clone()?;
    let ui = Theme::ui(cx);
    let focus = query.focus_handle(cx);
    let focused = focus.is_focused(window);
    let search = &view.search;
    let tip = |label: &'static str, action: &dyn Action| {
        ui::tooltip(label, ui::shortcut_in(action, &focus, window, cx))
    };
    let case = ui::toggle_button(
        "terminal-search-case",
        IconName::CaseSensitive,
        search.case_sensitive,
        ui,
    )
    .tooltip(tip(tr("Match Case"), &find_bar::ToggleCaseSensitive));
    let word = ui::toggle_button(
        "terminal-search-word",
        IconName::WholeWord,
        search.whole_word,
        ui,
    )
    .tooltip(tip(tr("Whole Word"), &find_bar::ToggleWholeWord));
    let regex = ui::toggle_button("terminal-search-regex", IconName::Regex, search.regex, ui)
        .tooltip(tip(tr("Regular Expression"), &find_bar::ToggleRegex));
    let clicked = focus.clone();
    let field = div()
        .w_full()
        .h(px(FIELD_HEIGHT))
        .pl(px(9.))
        .pr(px(3.))
        .flex()
        .items_center()
        .gap(px(2.))
        .rounded(px(7.))
        .border_1()
        .border_color(ui.input_border)
        .bg(ui.input_background)
        // Beside the text too.
        .on_mouse_down(MouseButton::Left, move |_, window, _| {
            window.prevent_default();
            window.focus(&clicked)
        })
        .child(
            icon(IconName::Search, ui.text_muted)
                .size(px(14.))
                .flex_none(),
        )
        .child(div().flex_1().min_w_0().px(px(4.)).child(query))
        .child(
            field_toggle(case).on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                toggle(view, |search| &mut search.case_sensitive, cx)
            })),
        )
        .child(
            field_toggle(word).on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                toggle(view, |search| &mut search.whole_word, cx)
            })),
        )
        .child(field_toggle(regex).on_click(
            cx.listener(|view, _: &ClickEvent, _, cx| toggle(view, |search| &mut search.regex, cx)),
        ));
    // In a narrow pane the field gives way first.
    Some(
        div()
            .map(|mut field| {
                field.style().flex_shrink = Some(FIELD_SHRINK);
                field
            })
            .w(px(FIELD_WIDTH))
            .min_w(px(FIELD_MIN_WIDTH))
            .child(ui::focus_field(field, "terminal-search-field", focused, ui)),
    )
}

/// The count of the matches and the buttons that go through them.
fn render_steps(
    view: &TerminalView,
    window: &Window,
    cx: &mut Context<TerminalView>,
) -> Vec<AnyElement> {
    let ui = Theme::ui(cx);
    // Tooltips show the keys as if focus were in the field: they are right in the terminal, too.
    let focus = match &view.search.query {
        Some(query) => query.focus_handle(cx),
        None => view.focus_handle.clone(),
    };
    let tip = |label: &'static str, action: &dyn Action, focus: &FocusHandle| {
        ui::tooltip(label, ui::shortcut_in(action, focus, window, cx))
    };
    let (text, color) = match counter(&view.search) {
        Counter::None => (None, ui.text_muted),
        Counter::Found(label) => (Some(label), ui.text_muted),
        Counter::Error(message) => (Some(message), ui.error),
    };
    // As the pane was drawn last.
    let pane = view.layout.as_ref().map_or(f32::INFINITY, |layout| {
        f32::from(layout.cell_width) * layout.columns as f32 + GRID_PADDING
    });
    let room = shows_steps(pane);
    // A long reason is cut in a narrow pane: the tooltip has it whole.
    let short = text
        .as_ref()
        .is_none_or(|text| text.chars().count() <= SHORT_ANSWER);
    let counter = div()
        .id("terminal-search-counter")
        .flex_shrink()
        .min_w(px(0.))
        .px(px(6.))
        .text_color(color)
        .when_some(text, |counter, text| {
            counter
                .tooltip(ui::tooltip(text.clone(), None))
                .child(div().min_w_0().truncate().child(text))
        });
    let counter = div()
        .flex_shrink()
        .min_w_0()
        .when(short, |counter| counter.flex_none())
        .flex()
        .child(counter)
        .when(room && view.search.active.is_some(), |counter| {
            counter.min_w(px(COUNTER_WIDTH))
        });
    let found = !view.search.matches.is_empty();
    let step_button =
        |id: &'static str, name: IconName| ui::icon_button(id, name, ui).size(px(BUTTON));
    let above = step_button("terminal-search-above", IconName::ArrowUp).tooltip(tip(
        tr("Match Above"),
        &find_bar::SelectNextMatch,
        &focus,
    ));
    let below = step_button("terminal-search-below", IconName::ArrowDown).tooltip(tip(
        tr("Match Below"),
        &find_bar::SelectPreviousMatch,
        &focus,
    ));
    let close_button = step_button("terminal-search-close", IconName::Close)
        .tooltip(tip(tr("Close"), &find_bar::Dismiss, &focus))
        .on_click(cx.listener(|view, _: &ClickEvent, window, cx| close(view, window, cx)));
    let above = above.when(found, |button| {
        button.on_click(cx.listener(|view, _: &ClickEvent, _, cx| step(view, true, cx)))
    });
    let below = below.when(found, |button| {
        button.on_click(cx.listener(|view, _: &ClickEvent, _, cx| step(view, false, cx)))
    });
    let mut steps = vec![counter.into_any_element()];
    if room {
        steps.push(ui::available(above, found).into_any_element());
        steps.push(ui::available(below, found).into_any_element());
    }
    steps.push(close_button.into_any_element());
    steps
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
    let ui = Theme::ui(cx);
    let bar = div()
        .key_context("FindBar")
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .px(px(10.))
        .py(px(4.))
        .border_b_1()
        .border_color(ui.divider)
        .font_family(theme::ui_font())
        .text_size(px(12.))
        .text_color(ui.foreground)
        .children(render_field(view, window, cx))
        .children(render_steps(view, window, cx));
    let bar = bar_actions(bar, cx);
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

/// The keys of the bar; in the terminal itself they are the program's.
fn bar_actions(bar: Div, cx: &mut Context<TerminalView>) -> Div {
    // ↵ goes up, to older output: see the module notes.
    bar.on_action(cx.listener(|view, _: &find_bar::SelectNextMatch, _, cx| step(view, true, cx)))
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
}
