//! The card of Flux's own question before an agent runs, tests or debugs something
//! ([`ToolApproval`]): what will run, whole, the facts to decide by, what has to stop, the answers.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use flux_agent::Session;
use flux_agent::session::Pending;
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Context, Div, FocusHandle, FontWeight, Pixels, SharedString, Stateful,
    Window, canvas, div, px,
};

use crate::api::ToolApproval;
use crate::chat::AgentChat;
use crate::model::cards::{
    CardState, Choice, Row, Sight, grant_words, rows, run_facts, run_stops, run_title, visible,
};
use crate::ui::blocks::text_lines;
use crate::ui::cards::{
    CardFit, CardParts, CardsState, answer_keys, code_box, folded_fit, render_buttons,
};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trn};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// The column of the facts' names.
pub(in crate::ui::cards) const NAMES: f32 = 150.;

/// So wide the facts' values want to be beside their names: with less they go under them.
pub(in crate::ui::cards) const VALUES: f32 = 145.;

/// So many facts are all in sight at once; more of them scroll.
pub(in crate::ui::cards) const FACTS: usize = 8;

/// Eight facts of one line and a half of the ninth, which says that there are more.
const FACTS_HEIGHT: f32 = 227.;

/// The window around a chat that hasn't been drawn yet.
const AROUND_CHAT: f32 = 128.;
const BESIDE_CHAT: f32 = 320.;

const HEAD: f32 = 24.;

impl CardsState {
    /// How high the chat is.
    pub(crate) fn chat_height(&self, window: &Window) -> f32 {
        let drawn = self.chat.get().map(|bounds| bounds.size.height);
        drawn.map_or(
            f32::from(window.viewport_size().height) - AROUND_CHAT,
            f32::from,
        )
    }

    fn chat_width(&self, window: &Window) -> f32 {
        let drawn = self.chat.get().map(|bounds| bounds.size.width);
        drawn.map_or(
            f32::from(window.viewport_size().width) - BESIDE_CHAT,
            f32::from,
        )
    }
}

/// What the card of `pending` has room for in its chat.
pub(in crate::ui::cards) fn run_card_fit(
    state: &CardsState,
    pending: &Pending,
    approval: &ToolApproval,
    model: &Session,
    folded: usize,
    window: &Window,
) -> CardFit {
    let (width, height) = (state.chat_width(window), state.chat_height(window));
    let code = visible(approval.code.trim_end());
    let facts = run_facts(approval, timeout_of(pending, model));
    let parts = CardParts {
        code: text_lines(
            &code,
            theme::code_font(),
            theme::TEXT_SM,
            CardFit::code_width(width),
            window,
        ),
        facts: facts
            .iter()
            .map(|(_, value)| value.chars().count())
            .collect(),
        stops: run_stops(approval).map(|words| words.chars().count()),
        keeps: approval.grant.is_some() && !pending.suppress_always_allow,
        folded: folded_fit(folded, height, state.all_folded).1,
    };
    CardFit::of(width, height, &parts)
}

/// The words of an answer in a tight card.
fn shorten(row: &mut Row) {
    match &row.choice {
        Choice::Allow { remember } if remember.is_empty() => row.label = tr("Allow").into(),
        Choice::Allow { .. } => row.label = tr("In session").into(),
        _ => {}
    }
}

/// The time the call gives its tests.
fn timeout_of(pending: &Pending, model: &Session) -> Option<u64> {
    let step = model.tool(&pending.tool_use_id)?;
    step.input["timeout_seconds"].as_u64()
}

/// Where the end of the card is noted, and where the chat is.
type Seen = (
    Rc<RefCell<Option<(String, Sight)>>>,
    Rc<Cell<Option<Bounds<Pixels>>>>,
);

/// The card; `seen` — it has the keys, which let the run go only while its end is in sight.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui::cards) fn render_run_card(
    pending: &Pending,
    approval: &ToolApproval,
    model: &Session,
    card: &CardState,
    fit: CardFit,
    seen: Option<Seen>,
    focus: &FocusHandle,
    ui: UiColors,
    window: &Window,
    cx: &mut Context<AgentChat>,
) -> AnyElement {
    let id = pending.id.as_str();
    let gap = px(if fit.tight { 6. } else { 10. });
    let keyboard = seen.is_some();
    let focused = keyboard && focus.is_focused(window);
    let keeps = approval.grant.as_ref();
    let keeps = keeps.map(|grant| visible(&grant_words(&grant.scope)));
    let keeps = keeps.filter(|_| !pending.suppress_always_allow);
    let mut rows = rows(pending, &model.info.cwd);
    if fit.tight {
        rows.iter_mut().for_each(shorten);
    }
    let buttons = render_buttons(pending, &rows, card, focused, keeps.as_deref(), ui, cx);
    let answers = answer_keys(id, keyboard, focus, cx)
        .child(buttons)
        .children(keeps.filter(|_| fit.keeps).map(|keeps| {
            div()
                .w_full()
                .min_w_0()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(keeps)
        }));
    let shown = SharedString::from(format!("claude-card-{id}"));
    let asked = render_asked(id, approval, timeout_of(pending, model), fit, ui);
    let stops = run_stops(approval).map(|stops| {
        let warning = render_stops(stops, ui).flex_none();
        warning.when(fit.tight, |warning| {
            warning.p_0().bg(gpui::transparent_black())
        })
    });
    let end = div()
        .relative()
        .flex_none()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(gap)
        .children(seen.map(|seen| note_sight(id, seen)))
        .children(stops)
        .child(answers.flex_none());
    let id = id.to_string();
    div()
        .id(shown)
        .flex_none()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(gap)
        .px(px(14.))
        .py(px(if fit.tight { 8. } else { 13. }))
        .rounded(px(ui::RADIUS_MD))
        .bg(ui.elevated)
        .border_1()
        .border_color(UiColors::tint(ui.warning, 0.48))
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |chat, _, window, cx| {
                // The chat under the card would take the focus by the same press.
                window.prevent_default();
                take_keys(chat, &id, window, cx);
            }),
        )
        // The answers stay in sight however long the command is.
        .max_h(px(fit.most))
        .children((!fit.tight).then(|| render_head(approval, ui).flex_none()))
        .child(asked)
        .children(fit.scrolls.then(|| below(ui).flex_none()))
        .child(end)
        .into_any_element()
}

/// Notes where the end of the card is drawn and what of the chat is in sight there.
fn note_sight(id: &str, (sight, chat): Seen) -> impl IntoElement {
    let id = id.to_string();
    let note = move |end: Bounds<Pixels>, _: (), window: &mut Window, _: &mut gpui::App| {
        let mut shown = window.content_mask().bounds;
        if let Some(chat) = chat.get() {
            shown = shown.intersect(&chat);
        }
        let sight_now = Sight {
            top: end.top().into(),
            bottom: end.bottom().into(),
            from: shown.top().into(),
            to: shown.bottom().into(),
        };
        sight.replace(Some((id, sight_now)));
    };
    canvas(|_, _, _| (), note).absolute().inset_0()
}

/// What will run and the facts.
fn render_asked(
    id: &str,
    approval: &ToolApproval,
    timeout: Option<u64>,
    fit: CardFit,
    ui: UiColors,
) -> impl IntoElement + use<> {
    let code = visible(approval.code.trim_end());
    let more = fit.cut.then(|| more_of(&code, ui));
    let code = div()
        .flex_none()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(code_box(id, code, fit.code, ui))
        .children(more);
    let facts = render_facts(id, &run_facts(approval, timeout), ui);
    div()
        .id(SharedString::from(format!("claude-card-asked-{id}")))
        .flex_initial()
        .min_h(px(48.))
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(if fit.tight { 6. } else { 10. }))
        .when(fit.scrolls, |part| part.overflow_y_scroll())
        .children(fit.tight.then(|| render_head(approval, ui).flex_none()))
        .child(code)
        .children(facts)
}

/// The card's question gets the keys, and with them its whole look.
pub(in crate::ui::cards) fn take_keys(
    chat: &mut AgentChat,
    id: &str,
    window: &mut Window,
    cx: &mut Context<AgentChat>,
) {
    if chat.cards.keyboard.as_deref() != Some(id) {
        chat.cards.keyboard = Some(id.to_string());
        if let Some(card) = chat.cards.cards.get_mut(id) {
            card.shown = Some(Instant::now());
        }
    }
    if let Some(focus) = &chat.cards.focus {
        window.focus(focus);
    }
    cx.notify();
}

/// The sign on its tile, what is asked, the tool's name at the right while it has room there.
fn render_head(approval: &ToolApproval, ui: UiColors) -> Div {
    let (glyph, title) = run_title(&approval.tool).unwrap_or((IconName::Shield, ""));
    let title = div()
        .flex_none()
        .max_w_full()
        .truncate()
        .text_size(px(theme::TEXT_MD))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ui.foreground)
        .child(title);
    let tag = ui::tag(approval.tool.clone(), ui)
        .font_family(theme::code_font())
        .flex_none()
        .max_w_full()
        .ml(px(9.));
    let line = |part: Div| {
        let line = div().h(px(HEAD)).max_w_full().flex().items_center();
        line.child(part)
    };
    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(9.))
        .child(
            div()
                .flex_none()
                .size(px(HEAD))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .bg(UiColors::tint(ui.warning, 0.16))
                .child(icon(glyph, ui.warning).size(px(14.))),
        )
        // One line: the tool's name that has no place beside the title wraps out of sight.
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h(px(HEAD))
                .overflow_hidden()
                .flex()
                .flex_wrap()
                .justify_between()
                .child(line(title))
                .child(line(tag)),
        )
}

/// "41 lines in all": the box shows the beginning.
fn more_of(code: &str, ui: UiColors) -> Div {
    div()
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.text_muted)
        .child(trn(
            code.lines().count(),
            "{n} line in all: scroll to see it whole",
            "{n} lines in all: scroll to see them whole",
        ))
}

/// Under the part that scrolls: its edge alone doesn't say that there is more.
fn below(ui: UiColors) -> Div {
    div()
        .w_full()
        .truncate()
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.text_muted)
        .child(tr("Scroll to see everything"))
}

fn render_facts(id: &str, facts: &[(&'static str, String)], ui: UiColors) -> Option<Stateful<Div>> {
    let rows = facts.iter().map(|(name, value)| {
        div()
            .w_full()
            .min_w_0()
            .flex_none()
            .flex()
            .flex_wrap()
            .gap_x(px(10.))
            .child(
                div()
                    .flex_none()
                    .w(px(NAMES))
                    .text_color(ui.text_muted)
                    .child(*name),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(VALUES))
                    .text_color(ui.foreground)
                    .child(value.clone()),
            )
    });
    (!facts.is_empty()).then(|| {
        div()
            .id(SharedString::from(format!("claude-card-facts-{id}")))
            .w_full()
            .min_w_0()
            .flex_none()
            .when(facts.len() > FACTS, |list| {
                list.max_h(px(FACTS_HEIGHT)).overflow_y_scroll()
            })
            .flex()
            .flex_col()
            .gap(px(5.))
            .px(px(11.))
            .py(px(9.))
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.editor)
            .text_size(px(theme::TEXT_SM))
            .children(rows)
    })
}

/// Something of the user's, or of another chat, makes room for it.
fn render_stops(stops: String, ui: UiColors) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_start()
        .gap(px(7.))
        .px(px(11.))
        .py(px(7.))
        .rounded(px(RADIUS_SM))
        .bg(UiColors::tint(ui.warning, 0.12))
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.foreground)
        .child(icon(IconName::Warning, ui.warning).size(px(13.)).mt(px(2.)))
        .child(div().flex_1().min_w_0().child(stops))
}
