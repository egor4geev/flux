//! The strips about what an agent runs or debugs in the window, under its session's row: what goes
//! on, how far it has come, and the buttons — open it, take the debugging over, stop it.

use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Entity, EntityId, FontWeight, Hsla,
    MouseButton, Pixels, SharedString, Stateful, TextRun, Window, canvas, div, font, px, relative,
};

use crate::api::{AgentConsoleEvent, LiveRunAction, LiveRunId, SessionRef};
use crate::model::console::{
    ConsoleRowKind, LiveFit, LiveLook, LiveStrip, Press, ProjectedRow, RowPresses, SHOWN_STRIPS,
    by_need, main_action, with_leaving,
};
use crate::session::AgentSession;
use crate::ui::console::implementations::agent_console::{GROUP_BORDER, LIST_INSET, ROW_PADDING};
use crate::ui::console::{AgentConsole, LiveRow, MAX_OPTIONS, ShownStrip};
use flux_base::components::{self as ui, RADIUS_SM, RADIUS_XS};
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{self, UiColors};

/// Inside a strip, from its frame.
const PADDING_X: f32 = 9.;
const PADDING_Y: f32 = 7.;
const BORDER: f32 = 1.;
/// Between its lines.
const LINE_GAP: f32 = 6.;
const TEXT_LINE: f32 = 18.;
const BAR: f32 = 4.;
const BUTTON: f32 = 24.;
const BUTTON_PADDING: f32 = 8.;
const BUTTON_TEXT: f32 = 11.5;
const BUTTON_GAP: f32 = 5.;
/// A button's sign and the gap to its word.
const SIGN: f32 = 13.;
const SIGN_ROOM: f32 = SIGN + 5.;
/// Below a strip, before what comes next.
const BELOW: f32 = 6.;
/// "2 more".
const MORE: f32 = 20.;

/// The word of a strip's button.
pub(in crate::ui::console) fn action_label(action: LiveRunAction) -> &'static str {
    match action {
        LiveRunAction::Open => tr("Open"),
        LiveRunAction::TakeOver => tr("Take Over"),
        LiveRunAction::GiveBack => tr("Return to Agent"),
        LiveRunAction::Stop => tr("Stop"),
    }
}

pub(in crate::ui::console) fn action_icon(action: LiveRunAction) -> IconName {
    match action {
        LiveRunAction::Open => IconName::ArrowUpRight,
        LiveRunAction::TakeOver => IconName::Hand,
        LiveRunAction::GiveBack => IconName::Agent,
        LiveRunAction::Stop => IconName::Stop,
    }
}

impl AgentConsole {
    /// What runs under a session's row: its own, and that of its subagents while they are collapsed.
    pub(in crate::ui::console) fn live_rows(
        &self,
        session: &Entity<AgentSession>,
        kind: &ConsoleRowKind,
        cx: &App,
    ) -> Vec<LiveRow> {
        let store = self.store.read(cx);
        let of = |session: &Entity<AgentSession>, subagent: Option<SharedString>| {
            store
                .live_runs(session.entity_id())
                .iter()
                .map(|run| LiveRow {
                    session: session.clone(),
                    strip: LiveStrip::of(run),
                    subagent: subagent.clone(),
                })
                .collect::<Vec<_>>()
        };
        let mut rows = of(session, None);
        if let ConsoleRowKind::Session {
            subagents_collapsed: true,
            parent_key: Some(parent),
            ..
        } = kind
        {
            for child in store.sessions() {
                let read = child.read(cx);
                let of_it = store
                    .parent_of_live(child, cx)
                    .or(read.parent_session_id())
                    .is_some_and(|id| id == parent);
                if of_it {
                    rows.extend(of(child, Some(read.title())));
                }
            }
        }
        by_need(&mut rows, |row| row.strip.id);
        rows
    }

    /// Before a frame: what can be pressed in its rows, from the top.
    pub(in crate::ui::console) fn note_presses(&mut self, rows: &[ProjectedRow], cx: &App) {
        let live = rows.iter().filter_map(|row| match &row.item {
            Some(SessionRef::Live(session)) => {
                Some((session.entity_id(), self.presses(session, &row.kind, cx)))
            }
            _ => None,
        });
        let live = live.collect();
        self.live.guard.note(live, Instant::now());
    }

    /// The question in sight under a session's row and the buttons of the strips in sight.
    fn presses(
        &self,
        session: &Entity<AgentSession>,
        kind: &ConsoleRowKind,
        cx: &App,
    ) -> RowPresses {
        let mut rows = self.live_rows(session, kind, cx);
        if !self.live.all.contains(&session.entity_id()) {
            rows.truncate(SHOWN_STRIPS);
        }
        let step = self.quick_question(session, cx).map_or(0, |it| it.step);
        let asked = session.read(cx).model().pending.first();
        let scaled = rows.iter().filter(|row| row.strip.share.is_some());
        RowPresses {
            scales: scaled.map(|row| row.strip.id).collect(),
            asks: asked.map(|asked| (asked.id.clone(), step)),
            strips: rows
                .into_iter()
                .flat_map(|row| {
                    let (id, actions) = (row.strip.id, row.strip.actions);
                    actions.into_iter().map(move |action| (id, action))
                })
                .collect(),
        }
    }

    /// A number key on the selected row: `true` — it isn't the card's. The answers of a waiting card
    /// come first, the buttons of the strips after them, as the row was drawn.
    pub(in crate::ui::console) fn press_live_button(
        &mut self,
        session: &Entity<AgentSession>,
        kind: &ConsoleRowKind,
        index: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        let id = session.entity_id();
        let Some(index) = index.checked_sub(self.card_keys(id)) else {
            return false;
        };
        let drawn = self.live.guard.row(id);
        let Some((run, action)) = drawn.and_then(|row| row.strips.get(index).copied()) else {
            return false;
        };
        if self.live.guard.takes(id, Press::Key, Instant::now()) {
            let rows = self.live_rows(session, kind, cx).into_iter();
            if let Some(row) = rows.into_iter().find(|row| row.strip.id == run) {
                self.press_live(row.session, run, action, cx);
            }
        }
        true
    }

    /// A button of a strip, or the same entry of the row's menu. What it was drawn for may be over.
    pub(in crate::ui::console) fn press_live(
        &mut self,
        session: Entity<AgentSession>,
        run: LiveRunId,
        action: LiveRunAction,
        cx: &mut Context<Self>,
    ) {
        let store = self.store.read(cx);
        let mut runs = store.live_runs(session.entity_id()).iter();
        if runs.any(|live| live.id == run && LiveStrip::of(live).actions.contains(&action)) {
            cx.emit(AgentConsoleEvent::LiveRun {
                session,
                run,
                action,
            });
        }
    }

    /// The strips of a row this frame: a new one opens, one whose run is over collapses.
    fn note_strips(&mut self, id: EntityId, rows: Vec<LiveRow>) {
        let first = !self.live.shown.contains_key(&id);
        let mut before = self.live.shown.remove(&id).unwrap_or_default();
        before.retain(|strip| {
            strip
                .gone
                .is_none_or(|gone| motion::running(gone, motion::EXIT))
        });
        let ids = |strips: &[ShownStrip]| strips.iter().map(|s| s.row.strip.id).collect::<Vec<_>>();
        let now: Vec<LiveRunId> = rows.iter().map(|row| row.strip.id).collect();
        let order = with_leaving(&ids(&before), &now);
        let mut rows = rows.into_iter();
        let mut strips = Vec::with_capacity(order.len());
        for run in order {
            let known = before.iter().position(|strip| strip.row.strip.id == run);
            let known = known.map(|at| before.remove(at));
            if now.contains(&run) {
                let since = match &known {
                    // It was leaving and is there again: it simply stands.
                    Some(known) => known.since.filter(|_| known.gone.is_none()),
                    None => (!first && motion::enabled()).then(Instant::now),
                };
                strips.extend(rows.next().map(|row| ShownStrip {
                    row,
                    since,
                    gone: None,
                }));
            } else if let Some(known) = known.filter(|_| motion::enabled()) {
                let gone = known.gone.or_else(|| Some(Instant::now()));
                strips.push(ShownStrip { gone, ..known });
            }
        }
        self.live.shown.insert(id, strips);
    }

    /// The strips under a session's row; `indent` is what the row itself keeps from the list's edge.
    pub(in crate::ui::console) fn render_live(
        &mut self,
        session: &Entity<AgentSession>,
        kind: &ConsoleRowKind,
        indent: f32,
        window: &Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let id = session.entity_id();
        let mut rows = self.live_rows(session, kind, cx);
        let count = rows.len();
        if count <= SHOWN_STRIPS {
            self.live.all.remove(&id);
        }
        let all = self.live.all.contains(&id);
        if !all {
            rows.truncate(SHOWN_STRIPS);
        }
        self.note_strips(id, rows);
        let strips = self
            .live
            .shown
            .get(&id)
            .filter(|strips| !strips.is_empty())?;
        let room = self.row_width(indent) - 2. * (BORDER + PADDING_X);
        let mut key = self.card_keys(id);
        let drawn: Vec<AnyElement> = strips
            .iter()
            .map(|shown| {
                let first_key = key;
                if shown.gone.is_none() {
                    key += shown.row.strip.actions.len();
                }
                self.render_strip(shown, first_key, room, window, ui, cx)
            })
            .collect();
        Some(
            div()
                .px(px(ROW_PADDING))
                .pb(px(3.))
                .flex()
                .flex_col()
                .children(drawn)
                .children(
                    (count > SHOWN_STRIPS)
                        .then(|| div().flex().child(self.render_rest(id, count, all, ui, cx))),
                )
                .into_any_element(),
        )
    }

    /// "2 more" under the strips in sight; pressed, all of them are.
    fn render_rest(
        &self,
        id: EntityId,
        count: usize,
        all: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let label = match all {
            true => tr("Show Fewer").to_string(),
            false => trn(count - SHOWN_STRIPS, "{n} more", "{n} more"),
        };
        div()
            .id(("claude-console-live-rest", id))
            .h(px(MORE))
            .px(px(6.))
            .mb(px(3.))
            .flex()
            .items_center()
            .rounded(px(RADIUS_XS))
            .cursor_pointer()
            .text_size(px(theme::TEXT_XS))
            .text_color(ui.text_soft)
            .hover(move |style| style.bg(ui.pressed))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if !this.live.all.remove(&id) {
                    this.live.all.insert(id);
                }
                cx.notify();
            }))
            .child(label)
    }

    /// A strip, as tall as it has come so far.
    fn render_strip(
        &self,
        shown: &ShownStrip,
        first_key: usize,
        room: f32,
        window: &Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = &shown.row;
        let bar = if row.strip.share.is_some() {
            BAR + LINE_GAP
        } else {
            0.
        };
        let height = 2. * (PADDING_Y + BORDER) + TEXT_LINE + bar + LINE_GAP + BUTTON;
        let there = match (shown.gone, shown.since) {
            (Some(gone), _) => 1. - motion::animate(gone, motion::EXIT, window),
            (None, Some(since)) => motion::animate(since, motion::SMOOTH, window),
            (None, None) => 1.,
        }
        .clamp(0., 1.);
        let color = look_color(row.strip.look, ui);
        let box_ = div()
            .flex_none()
            .h(px(height))
            .rounded(px(RADIUS_SM))
            // The tint is the strip's own: a selected row doesn't change it.
            .bg(ui.island)
            .child(
                div()
                    .size_full()
                    .px(px(PADDING_X))
                    .py(px(PADDING_Y))
                    .rounded(px(RADIUS_SM))
                    .border(px(BORDER))
                    .border_color(UiColors::tint(color, 0.32))
                    .bg(UiColors::tint(color, 0.1))
                    .flex()
                    .flex_col()
                    .gap(px(LINE_GAP))
                    .child(strip_words(row, color, room, window, ui))
                    .children(row.strip.share.map(|share| strip_bar(share, color, ui)))
                    .child(self.strip_buttons(row, first_key, room, window, ui, cx)),
            );
        let slot = div()
            .flex_none()
            .h(px((height + BELOW) * there))
            .overflow_hidden()
            .opacity(there)
            .child(box_);
        match shown.gone {
            Some(_) => motion::inert(slot).into_any_element(),
            None => slot.into_any_element(),
        }
    }

    fn strip_buttons(
        &self,
        row: &LiveRow,
        first_key: usize,
        room: f32,
        window: &Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let actions = &row.strip.actions;
        let main = main_action(actions);
        let measure = |action: LiveRunAction| {
            text_width(
                action_label(action),
                BUTTON_TEXT,
                FontWeight::MEDIUM,
                window,
            )
        };
        let words: Vec<f32> = actions.iter().map(|action| measure(*action)).collect();
        let around = 2. * (BUTTON_PADDING + 1.);
        let fit = LiveFit::of(
            &words,
            main.map_or(0., measure),
            (around, SIGN_ROOM, BUTTON + 2., BUTTON_GAP),
            room,
        );
        div()
            .flex()
            .items_center()
            .gap(px(BUTTON_GAP))
            .children(actions.iter().enumerate().map(|(index, action)| {
                let action = *action;
                let named = match fit {
                    LiveFit::Full | LiveFit::Words => true,
                    LiveFit::Main => Some(action) == main,
                    LiveFit::Signs => false,
                };
                let signed = fit != LiveFit::Words;
                let key = first_key + index;
                let digit = (key < MAX_OPTIONS).then(|| (key + 1).to_string().into());
                let id =
                    SharedString::from(format!("claude-console-live-{:?}-{index}", row.strip.id));
                let (session, run) = (row.session.clone(), row.strip.id);
                let row_id = session.entity_id();
                strip_button(id, action, named, signed, ui)
                    .tooltip(ui::tooltip(action_about(action), digit))
                    // The row under the button stays as it is: neither selected nor opened.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        let guard = &this.live.guard;
                        if guard.takes(row_id, Press::Click, Instant::now()) {
                            this.press_live(session.clone(), run, action, cx);
                        }
                    }))
            }))
    }

    /// How wide what is in a live session's row is drawn: all that is measured before it is drawn
    /// has this width. `indent` is what the row itself keeps from the list's edge.
    pub(in crate::ui::console) fn row_width(&self, indent: f32) -> f32 {
        self.live.width.get() - 2. * (LIST_INSET + GROUP_BORDER + ROW_PADDING) - indent
    }

    /// Notes the console's width: another one draws the console once more.
    pub(in crate::ui::console) fn measure(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (width, console) = (self.live.width.clone(), cx.weak_entity());
        let measure = move |bounds: Bounds<Pixels>, _: &mut Window, cx: &mut App| {
            let now = f32::from(bounds.size.width);
            if width.replace(now) == now {
                return;
            }
            let console = console.clone();
            cx.defer(move |cx| {
                console.update(cx, |_, cx| cx.notify()).ok();
            });
        };
        canvas(measure, |_, _, _, _| {}).absolute().inset_0()
    }
}

/// What the button does, for its tooltip.
fn action_about(action: LiveRunAction) -> &'static str {
    match action {
        LiveRunAction::Open => tr("Open"),
        LiveRunAction::TakeOver => tr("Take over: you go on, the agent waits"),
        LiveRunAction::GiveBack => tr("Return to the agent: it goes on from here"),
        LiveRunAction::Stop => tr("Stop"),
    }
}

/// Small red words on a tinted strip: the plain red has less than 4.5 : 1 there.
fn red_words(ui: UiColors) -> Hsla {
    motion::mix(ui.error, ui.foreground, 0.3)
}

fn look_color(look: LiveLook, ui: UiColors) -> Hsla {
    match look {
        LiveLook::Program | LiveLook::Tests => ui.accent,
        LiveLook::Debugging => ui.warning,
        LiveLook::Taken => ui.success,
    }
}

/// The sign, what goes on — cut before its line number when it is long — and the failed tests.
fn strip_words(
    row: &LiveRow,
    color: Hsla,
    room: f32,
    window: &Window,
    ui: UiColors,
) -> Stateful<Div> {
    let strip = &row.strip;
    let failed = strip.failed.clone();
    let measure = |text: &str| text_width(text, theme::TEXT_SM, FontWeight::MEDIUM, window);
    let taken = SIGN
        + LINE_GAP
        + failed
            .as_deref()
            .map_or(0., |text| measure(text) + LINE_GAP);
    let words = match measure(&strip.words) + measure(&strip.tail) + taken <= room {
        true => &strip.words,
        false => &strip.short,
    };
    let sign = match (strip.look, strip.going) {
        (LiveLook::Tests | LiveLook::Program, true) => div()
            .flex_none()
            .w(px(SIGN))
            .flex()
            .justify_center()
            .child(ui::pulse_dot(
                SharedString::from(format!("claude-console-live-beat-{:?}", strip.id)),
                7.,
                color,
            ))
            .into_any_element(),
        (LiveLook::Tests, false) => icon(IconName::Flask, color)
            .size(px(SIGN))
            .into_any_element(),
        (LiveLook::Program, false) => icon(IconName::Play, color)
            .size(px(SIGN))
            .into_any_element(),
        (LiveLook::Debugging | LiveLook::Taken, _) => {
            icon(IconName::Bug, color).size(px(SIGN)).into_any_element()
        }
    };
    div()
        .id(SharedString::from(format!(
            "claude-console-live-words-{:?}",
            strip.id
        )))
        .tooltip(ui::tooltip(about(row), None))
        .h(px(TEXT_LINE))
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(LINE_GAP))
        .text_size(px(theme::TEXT_SM))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ui.foreground)
        .child(sign)
        .child(
            div()
                .min_w_0()
                .flex()
                .child(div().min_w_0().truncate().child(words.clone()))
                .child(div().flex_none().child(strip.tail.clone())),
        )
        .children(failed.map(|failed| div().flex_none().text_color(red_words(ui)).child(failed)))
}

/// The strip's words whole, what runs and whose it is.
fn about(row: &LiveRow) -> String {
    let mut text = row.strip.text();
    if !text.contains(&row.strip.title) {
        text = format!("{text}\n{}", row.strip.title);
    }
    match &row.subagent {
        Some(subagent) => format!("{text}\n{}", trf("Agent: {0}", &[subagent])),
        None => text,
    }
}

fn strip_bar(share: f32, color: Hsla, ui: UiColors) -> Div {
    div()
        .flex_none()
        .h(px(BAR))
        .overflow_hidden()
        .rounded(px(BAR / 2.))
        .bg(ui.pressed)
        .child(
            div()
                .h_full()
                .w(relative(share))
                .rounded(px(BAR / 2.))
                .bg(color),
        )
}

/// A button of a strip: `named` with its word, `signed` with its sign.
fn strip_button(
    id: SharedString,
    action: LiveRunAction,
    named: bool,
    signed: bool,
    ui: UiColors,
) -> Stateful<Div> {
    let (fill, border, text) = match action {
        LiveRunAction::Open => (ui.input_background, ui.input_border, ui.foreground),
        LiveRunAction::TakeOver | LiveRunAction::GiveBack => (
            UiColors::tint(ui.accent, 0.2),
            UiColors::tint(ui.accent, 0.48),
            ui.foreground,
        ),
        LiveRunAction::Stop => (
            UiColors::tint(ui.error, 0.08),
            UiColors::tint(ui.error, 0.35),
            red_words(ui),
        ),
    };
    let sign = match action {
        LiveRunAction::Open => ui.text_soft,
        LiveRunAction::TakeOver | LiveRunAction::GiveBack => ui.accent_text,
        LiveRunAction::Stop => ui.error,
    };
    let group = SharedString::from(format!("{id}-group"));
    div()
        .id(id)
        .group(group.clone())
        .relative()
        .flex_none()
        .h(px(BUTTON))
        .map(|button| match named {
            true => button.px(px(BUTTON_PADDING)),
            false => button.w(px(BUTTON + 2.)).justify_center(),
        })
        .flex()
        .items_center()
        .gap(px(SIGN_ROOM - SIGN))
        .whitespace_nowrap()
        .rounded(px(RADIUS_XS + 1.))
        .border_1()
        .border_color(border)
        .bg(fill)
        .cursor_pointer()
        .text_size(px(BUTTON_TEXT))
        .font_weight(FontWeight::MEDIUM)
        .text_color(text)
        .active(motion::press)
        // Laid over the fill, that the tint of the button stays under the pointer.
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(RADIUS_XS))
                .group_hover(group, move |style| style.bg(ui.hover)),
        )
        .children(signed.then(|| icon(action_icon(action), sign).size(px(SIGN))))
        .children(named.then(|| action_label(action)))
}

fn text_width(text: &str, size: f32, weight: FontWeight, window: &Window) -> f32 {
    let mut font = font(theme::ui_font());
    font.weight = weight;
    let run = TextRun {
        len: text.len(),
        font,
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text = SharedString::from(text.to_string());
    let line = window
        .text_system()
        .shape_line(text, px(size), &[run], None);
    f32::from(line.width).ceil()
}
