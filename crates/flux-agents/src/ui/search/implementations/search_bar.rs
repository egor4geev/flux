use gpui::prelude::*;
use gpui::{
    Action, AnyElement, ClickEvent, Context, FocusHandle, Focusable, Window, canvas, div, px,
};

use crate::chat::AgentChat;
use crate::transcript;
use crate::ui::search::ChatSearch;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme};
use flux_base::{components as ui, find_bar, motion};

// --- The bar ---

/// ⌘F, ⌘G and ⇧⌘G on the chat (the window's find bar actions, caught before the window's).
pub fn actions(root: gpui::Div, cx: &mut Context<AgentChat>) -> gpui::Div {
    root.on_action(
        cx.listener(|chat, _: &find_bar::Deploy, window, cx| chat.deploy_search(window, cx)),
    )
    .on_action(
        cx.listener(|chat, _: &find_bar::DeployReplace, window, cx| chat.deploy_search(window, cx)),
    )
    .on_action(cx.listener(|chat, _: &find_bar::FindNext, window, cx| {
        if chat.search_is_open() {
            chat.step_search(true, cx)
        } else {
            chat.deploy_search(window, cx)
        }
    }))
    .on_action(cx.listener(|chat, _: &find_bar::FindPrevious, window, cx| {
        if chat.search_is_open() {
            chat.step_search(false, cx)
        } else {
            chat.deploy_search(window, cx)
        }
    }))
}

/// The bar at the top of the chat while the search is open: the query, "3 / 12", the arrows,
/// close. It slides down as it opens and back up after it closed, taking no input then.
pub fn render_bar(
    chat: &mut AgentChat,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) -> Option<AnyElement> {
    let open = chat.search.is_some();
    let (t, shown) = chat.search_slide.revealed();
    if !open && (t >= 1. || shown <= 0.) {
        chat.search_slide.closed = None;
    }
    let search = chat.search.as_ref().or(chat.search_slide.closed.as_ref())?;
    let ui = Theme::ui(cx);
    let row = render_row(search, window, cx);
    let bar =
        transcript::column(
            div()
                .key_context("FindBar")
                .pt(px(8.))
                .pb(px(6.))
                .font_family(theme::ui_font())
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.foreground)
                .on_action(cx.listener(|chat, _: &find_bar::SelectNextMatch, _, cx| {
                    chat.step_search(true, cx)
                }))
                .on_action(
                    cx.listener(|chat, _: &find_bar::SelectPreviousMatch, _, cx| {
                        chat.step_search(false, cx)
                    }),
                )
                .on_action(cx.listener(|chat, _: &find_bar::Dismiss, window, cx| {
                    chat.close_search(window, cx)
                }))
                .on_action(
                    cx.listener(|chat, _: &find_bar::ToggleCaseSensitive, _, cx| {
                        chat.toggle_search_case(cx)
                    }),
                )
                // ⌥↵ and ⇥ have nothing to do in a one-field bar.
                .on_action(cx.listener(|_, _: &find_bar::SelectAllMatches, _, _| {}))
                .on_action(cx.listener(|_, _: &find_bar::FocusNextField, _, _| {}))
                .child(row),
        )
        .flex_none()
        .relative()
        // Its height, for the slide (the first slide starts from the frame that measured it).
        .child({
            let height = chat.search_slide.height.clone();
            canvas(
                move |bounds, window, _| {
                    let measured = f32::from(bounds.size.height);
                    if height.replace(measured) != measured {
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
        });
    // Sliding down from the top of the chat: the room it takes grows, the bar comes down within
    // it, fading in over the first half; closing, it slides back up. At rest, it lays out as is.
    if t >= 1. {
        return Some(bar.into_any_element());
    }
    window.request_animation_frame();
    let height = chat.search_slide.height.get();
    let bar = div()
        .flex_none()
        .flex()
        .flex_col()
        .overflow_hidden()
        .h(px(height * shown))
        .child(
            bar.opacity((shown / 0.5).clamp(0., 1.))
                .transform_translate(px(0.), px(-height * (1. - shown))),
        );
    Some(if open {
        bar.into_any_element()
    } else {
        motion::inert(bar).into_any_element()
    })
}

/// The bar itself: the query, how many matches, the case, the arrows, close.
fn render_row(search: &ChatSearch, window: &Window, cx: &Context<AgentChat>) -> gpui::Div {
    let ui = Theme::ui(cx);
    let query = search.query.clone();
    let focus = query.focus_handle(cx);
    let tip = |label: &'static str, action: &dyn Action, focus: &FocusHandle| {
        ui::tooltip(tr(label), ui::shortcut_in(action, focus, window, cx))
    };
    let has_matches = search.total > 0;
    let counter = (!search.needle.is_empty()).then(|| {
        let label = find_bar::counter_label(search.total, search.current, false);
        div()
            .flex_none()
            .px(px(4.))
            .whitespace_nowrap()
            .text_color(if has_matches { ui.text_muted } else { ui.error })
            .child(label)
    });
    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(2.))
        .py(px(4.))
        .pl(px(10.))
        .pr(px(5.))
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .border_color(ui.divider)
        .bg(ui.input_background)
        .shadow(ui::island_shadow(ui))
        .child(
            icon(IconName::Search, ui.text_muted)
                .size(px(14.))
                .flex_none(),
        )
        .child(div().flex_1().min_w_0().ml(px(4.)).child(query))
        .children(counter)
        .child(
            ui::toggle_button(
                "claude-search-case",
                IconName::CaseSensitive,
                search.case_sensitive,
                ui,
            )
            .tooltip(tip("Match Case", &find_bar::ToggleCaseSensitive, &focus))
            .on_click(cx.listener(|chat, _: &ClickEvent, _, cx| chat.toggle_search_case(cx))),
        )
        .child(
            ui::icon_button("claude-search-above", IconName::ChevronUp, ui)
                .when(!has_matches, |button| button.opacity(0.5))
                .tooltip(tip("Match Above", &find_bar::SelectNextMatch, &focus))
                .on_click(cx.listener(|chat, _: &ClickEvent, _, cx| chat.step_search(true, cx))),
        )
        .child(
            ui::icon_button("claude-search-below", IconName::ChevronDown, ui)
                .when(!has_matches, |button| button.opacity(0.5))
                .tooltip(tip("Match Below", &find_bar::SelectPreviousMatch, &focus))
                .on_click(cx.listener(|chat, _: &ClickEvent, _, cx| chat.step_search(false, cx))),
        )
        .child(
            ui::icon_button("claude-search-close", IconName::Close, ui)
                .tooltip(tip("Close", &find_bar::Dismiss, &focus))
                .on_click(
                    cx.listener(|chat, _: &ClickEvent, window, cx| chat.close_search(window, cx)),
                ),
        )
}
