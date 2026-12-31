//! The other questions while one of them is being answered: a line each, and only so many that the
//! one that is being answered keeps its place.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, MouseButton, SharedString, Stateful, div, px};

use crate::chat::AgentChat;
use crate::model::cards::visible_line;
use crate::ui::cards::{CardsState, FoldedCard, take_keys};
use flux_base::components as ui;
use flux_base::i18n::{tr, trn};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// The message field with its strip and the gaps around the card; the field without the strip;
/// between the cards.
const FIELD: f32 = 178.;
const FIELD_ALONE: f32 = 142.;
const BETWEEN: f32 = 16.;

const ROW: f32 = 36.;
const GAP: f32 = 6.;
/// "3 more questions".
const REST: f32 = 24.;

/// In a chat lower than this the other questions are a count.
const LOW: f32 = 560.;

/// So many lines stand in a chat of an ordinary height; all of them scroll in the place of so many.
const SHOWN: usize = 2;
const OPENED: f32 = 3.5;
const OPENED_LOW: f32 = 1.5;

/// How many of `count` other questions stand in a chat `height` high, and how much place the whole
/// group takes. `all` — the user has opened all of them.
pub(in crate::ui::cards) fn folded_fit(count: usize, height: f32, all: bool) -> (usize, f32) {
    let rows = |rows: f32| (rows * (ROW + GAP) - GAP).max(0.);
    let most = if height < LOW { 0 } else { SHOWN };
    if count <= most.max(1) {
        return (count, rows(count as f32));
    }
    let opened = if height < LOW { OPENED_LOW } else { OPENED };
    match all {
        true => (count, rows((count as f32).min(opened)) + GAP + REST),
        false if most == 0 => (0, REST),
        false => (most, rows(most as f32) + GAP + REST),
    }
}

/// How high the agent's own card may be under so many folded questions, for the message field to
/// stay in sight, and whether the strip over the field has a place too.
pub(in crate::ui::cards) fn room_beside(count: usize, height: f32, all: bool) -> (f32, bool) {
    let strip = height >= LOW;
    let field = if strip { FIELD } else { FIELD_ALONE };
    let left = height - field - folded_fit(count, height, all).1 - BETWEEN;
    (left.max(0.), strip)
}

/// The group: its lines and what opens the rest of them.
pub(in crate::ui::cards) fn render_folded(
    state: &CardsState,
    asked: &[FoldedCard],
    height: f32,
    ui: UiColors,
    cx: &mut Context<AgentChat>,
) -> Option<AnyElement> {
    if asked.is_empty() {
        return None;
    }
    let count = asked.len();
    let (shown, taken) = folded_fit(count, height, state.all_folded);
    let rows = asked.iter().take(shown);
    let rows: Vec<_> = rows.map(|folded| render_row(folded, ui, cx)).collect();
    let opens = state.all_folded || shown < count;
    let lines = div()
        .id("claude-cards-folded")
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .when(state.all_folded && opens, |lines| {
            lines.max_h(px(taken - GAP - REST)).overflow_y_scroll()
        })
        .children(rows);
    let rest = opens.then(|| render_rest(count - shown, ui, cx));
    Some(
        div()
            .flex_none()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .when(shown > 0, |group| group.child(lines))
            .children(rest)
            .into_any_element(),
    )
}

/// "3 more questions"; pressed, all of them are in sight.
fn render_rest(hidden: usize, ui: UiColors, cx: &mut Context<AgentChat>) -> Div {
    let label = match hidden {
        0 => tr("Show Fewer").to_string(),
        hidden => trn(hidden, "{n} more question", "{n} more questions"),
    };
    let button = div()
        .id("claude-cards-rest")
        .h(px(REST))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(ui::RADIUS_XS))
        .cursor_pointer()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_soft)
        .hover(move |style| style.bg(ui.hover))
        .on_mouse_down(MouseButton::Left, ui::keep_focus)
        .on_click(cx.listener(|chat, _: &ClickEvent, _, cx| {
            chat.cards.all_folded = !chat.cards.all_folded;
            cx.notify();
        }))
        .child(label);
    div().flex().child(button)
}

/// One more question: a line with what it asks. A press opens it in place of the other.
fn render_row(folded: &FoldedCard, ui: UiColors, cx: &mut Context<AgentChat>) -> Stateful<Div> {
    let id = folded.id.clone();
    let color = folded.color;
    div()
        .id(SharedString::from(format!("claude-card-folded-{id}")))
        .flex_none()
        .w_full()
        .min_w_0()
        .h(px(ROW))
        .overflow_hidden()
        .flex()
        .items_center()
        .gap(px(9.))
        .px(px(14.))
        .rounded(px(ui::RADIUS_MD))
        .bg(ui.elevated)
        .border_1()
        .border_color(UiColors::tint(color, 0.3))
        .cursor_pointer()
        .hover(|row| row.bg(ui.hover))
        .on_click(cx.listener(move |chat, _, window, cx| take_keys(chat, &id, window, cx)))
        .child(icon(folded.glyph, color).flex_none().size(px(14.)))
        .child(
            div()
                .flex_initial()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.foreground)
                .child(folded.title.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .when(folded.code, |line| line.font_family(theme::code_font()))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(visible_line(&folded.detail)),
        )
        .child(
            icon(IconName::ChevronDown, ui.text_muted)
                .flex_none()
                .size(px(12.)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_questions_leave_the_place_to_the_one_being_answered() {
        assert_eq!(folded_fit(0, 700., false), (0, 0.));
        assert_eq!(folded_fit(2, 700., false), (2, 78.));
        let (shown, taken) = folded_fit(5, 700., false);
        assert!(shown == 2 && taken < 110.);
        assert_eq!(folded_fit(9, 700., false), (shown, taken));
        // A low chat: one line, or a count.
        assert_eq!(folded_fit(1, 490., false), (1, ROW));
        assert_eq!(folded_fit(5, 490., false), (0, REST));
        // The agent's own card gets what the message field and the lines leave.
        let (room, strip) = room_beside(1, 490., false);
        assert!(!strip && room + FIELD_ALONE + ROW + BETWEEN == 490.);
        assert!(room_beside(1, 700., false).1);
        assert_eq!(room_beside(1, 120., false).0, 0.);
        // Opened, they scroll in a place of their own.
        assert!(folded_fit(9, 700., true).1 < 180.);
        assert!(folded_fit(9, 490., true).1 < 90.);
    }
}
