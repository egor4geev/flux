use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use flux_agent::{EntryKind, Status};
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, Entity, ImageFormat, WeakEntity, Window, div, list, px};

use crate::agents::chat::ClaudeChat;
use crate::agents::ui::transcript::{
    Item, LiveBlock, Redraw, Renderer, activity_line, agent_activity_line, agent_running,
    agent_task, empty_state, find_tool, leads_turn, request_tick, scope_entries, top_gap,
};
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::motion::{self, Appear};
use crate::base::region_guard::{self, Verdict};
use crate::base::selection;
use crate::base::theme::Theme;
use crate::i18n::tr;

/// The conversation's column: centered, at most this wide (the chat as an editor tab); the field
/// and the cards under it keep to the same column.
pub const COLUMN_MAX_WIDTH: f32 = 780.;

/// The column's inset from the island's edges.
pub const COLUMN_INSET: f32 = 14.;

/// The size of the conversation's text.
const CHAT_TEXT: f32 = 13.5;

/// UI scenarios can't click: `FLUX_SCENARIO_CLAUDE_EXPANDED=1` shows every row expanded.
#[cfg(feature = "scenario")]
pub(in crate::agents::ui::transcript) fn expand_all() -> bool {
    std::env::var_os("FLUX_SCENARIO_CLAUDE_EXPANDED").is_some_and(|value| !value.is_empty())
}

#[cfg(not(feature = "scenario"))]
pub(in crate::agents::ui::transcript) fn expand_all() -> bool {
    false
}

pub(crate) fn image_format(media_type: &str) -> ImageFormat {
    match media_type {
        "image/jpeg" | "image/jpg" => ImageFormat::Jpeg,
        "image/gif" => ImageFormat::Gif,
        "image/webp" => ImageFormat::Webp,
        _ => ImageFormat::Png,
    }
}

// --- The view ---

/// The conversation's column around `child`: centered, at most [`COLUMN_MAX_WIDTH`] wide, inset
/// from the island's edges. The chat puts its cards and field in the same column.
pub fn column(child: impl IntoElement) -> Div {
    div().w_full().flex().justify_center().child(
        div()
            .w_full()
            .max_w(px(COLUMN_MAX_WIDTH))
            .px(px(COLUMN_INSET))
            .child(child),
    )
}

/// The conversation filling the chat (the "↓" button over it while scrolled up), and the line of
/// what Claude does now under it; tips in an empty session.
pub fn render(chat: &ClaudeChat, window: &mut Window, cx: &mut Context<ClaudeChat>) -> AnyElement {
    let ui = Theme::ui(cx);
    let weak = cx.weak_entity();
    let state = chat.shown_transcript();
    // A glide steps each frame (in `sync`) while it runs.
    if state.glide.get().is_some() {
        window.request_animation_frame();
    }
    state.frame.set(state.frame.get() + 1);
    state.last_drawn.set(Instant::now());
    state.thumb_probe.set(false);
    selection::prune(&state.drawn, state.frame.get(), state.selection.as_ref());
    let session = chat.session().read(cx);
    let model = session.model();
    let descriptor = session.descriptor();
    let agent = state.scope.and_then(|tool| find_tool(&model.entries, tool));
    let activity = match agent {
        None => activity_line(model, descriptor, ui),
        Some(tool) => agent_activity_line(tool, ui),
    };
    if let Some(tool) = agent
        && scope_entries(model, state.scope).is_empty()
    {
        // The subagent hasn't said anything yet: its task, and that it starts.
        return div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .justify_end()
            .child(column(agent_task(tool, ui)).pb(px(8.)))
            .children(activity)
            .into_any_element();
    }
    if model.entries.is_empty() {
        let starting = matches!(model.status, Status::Starting);
        return div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(empty_state(descriptor, starting, ui))
            .children(activity)
            .into_any_element();
    }
    let jump_button = || {
        let weak = weak.clone();
        div().absolute().bottom(px(10.)).right(px(12.)).child(
            div()
                .id("claude-jump-to-latest")
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(14.))
                .bg(ui.elevated)
                .border_1()
                .border_color(ui.elevated_border)
                .shadow(ui::popover_shadow(ui))
                .cursor_pointer()
                .hover(move |style| style.bg(ui.hover))
                .active(motion::press)
                .tooltip(ui::tooltip(tr("Jump to Latest"), None))
                .child(icon(IconName::ArrowDown, ui.text_muted).size(px(14.)))
                .on_click(move |_, _, cx| {
                    weak.update(cx, |chat, cx| {
                        chat.shown_transcript().scroll_to_bottom();
                        cx.notify();
                    })
                    .ok();
                }),
        )
    };
    // It pops up where it sits as the user leaves the end; as the view comes back (or sets off
    // there after a click), it fades out into its corner, taking no input.
    let away = !state.at_bottom() && !state.gliding_to_end();
    if away {
        state.jump_left.set(None);
    } else if state.jump_shown.get() && motion::enabled() {
        state.jump_left.set(Some(Instant::now()));
    }
    state.jump_shown.set(away);
    let jump = if away {
        Some(Appear::pop((1., 1.)).apply("claude-jump-appear", jump_button()))
    } else {
        state
            .jump_left
            .get()
            .filter(|since| motion::running(*since, motion::EXIT))
            .map(|since| {
                let progress = motion::animate(since, motion::EXIT, window);
                motion::inert(motion::leaving_style(jump_button(), progress, (1., 1.)))
                    .into_any_element()
            })
    };
    let items = {
        let weak = weak.clone();
        list(state.list.clone(), move |index, window, cx| {
            render_item(&weak, index, window, cx)
        })
        .size_full()
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .text_size(px(CHAT_TEXT))
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(items)
                .children(jump)
                .child(selection::drag_listener(weak.clone())),
        )
        .children(activity)
        .into_any_element()
}

/// One item of the main conversation, in the column, with the space above it.
fn render_item(
    chat: &WeakEntity<ClaudeChat>,
    index: usize,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(entity) = chat.upgrade() else {
        return div().into_any_element();
    };
    let (element, redraw, pending) = item_element(&entity, chat, index, cx);
    // Thumbnails asked for while drawing: decoded at the next sync.
    if !entity
        .read(cx)
        .shown_transcript()
        .wanted
        .borrow()
        .is_empty()
    {
        let chat = chat.clone();
        cx.defer(move |cx| {
            chat.update(cx, |_, cx| cx.notify()).ok();
        });
    }
    match redraw {
        Redraw::Frame => window.request_animation_frame(),
        Redraw::Tick => request_tick(chat, &pending, cx),
        Redraw::None => {}
    }
    element
}

/// [`render_item`]'s element, and how soon what moves in it wants the next frame.
fn item_element(
    entity: &Entity<ClaudeChat>,
    chat: &WeakEntity<ClaudeChat>,
    index: usize,
    cx: &App,
) -> (AnyElement, Redraw, Rc<Cell<bool>>) {
    let chat_view = entity.read(cx);
    let session = chat_view.session().clone();
    let model = session.read(cx).model();
    let state = chat_view.shown_transcript();
    let agent = state.scope.and_then(|tool| find_tool(&model.entries, tool));
    let entries = scope_entries(model, state.scope);
    let pending = state.tick_pending.clone();
    let Some(item) = state
        .items
        .get(index)
        .copied()
        .filter(|item| item.range().end <= entries.len())
    else {
        return (div().into_any_element(), Redraw::None, pending);
    };
    let theme = Theme::get(cx);
    let session_ref = session.read(cx);
    let renderer = Renderer {
        ui: theme.ui,
        theme,
        state,
        chat: chat.clone(),
        session: &session,
        descriptor: session_ref.descriptor(),
        can_rollback: session_ref.capabilities().file_rollback,
        model,
        plugin_tools: session_ref.plugin_tools(),
        root: &model.info.cwd,
        tasks: &model.tasks,
        agent: agent.is_some(),
        block: chat_view.region_refusal().map(|refusal| LiveBlock {
            refusal: refusal.clone(),
            checking: region_guard::verdict_for(session_ref.agent_id().as_str(), cx)
                == Verdict::Checking,
        }),
        marks: RefCell::new(HashMap::new()),
        redraw: Cell::new(Redraw::None),
    };
    let lead = leads_turn(entries, &state.items, index);
    let last = index + 1 == state.items.len();
    let working = match agent {
        None => model.status.is_working(),
        Some(tool) => agent_running(tool),
    };
    let body = match item {
        Item::Entry(entry) => renderer.top_entry(&entries[entry], lead),
        Item::Group { start, end } => {
            let live = last && working;
            renderer.claude(lead, renderer.group(&entries[start..end], live))
        }
    };
    // A subagent's conversation starts with its task (part 10.2).
    let body = match agent.filter(|_| index == 0) {
        Some(tool) => div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(agent_task(tool, theme.ui))
            .child(body)
            .into_any_element(),
        None => body,
    };
    let body = renderer.arrival(&entries[item.range().start], body);
    let element = column(body)
        .pt(px(top_gap(entries, &state.items, index)))
        .when(last, |item| item.pb(px(12.)))
        .into_any_element();
    (element, renderer.redraw.get(), pending)
}

/// Thinking that is over with nothing to show — no text (the CLI didn't summarize it) and no
/// known time — and an empty text: no row, the activity line said it while it lasted.
pub(in crate::agents::ui::transcript) fn is_hidden(kind: &EntryKind) -> bool {
    match kind {
        EntryKind::Thinking {
            text,
            streaming: false,
            duration,
            ..
        } => text.trim().is_empty() && duration.is_none_or(|duration| duration.as_secs() == 0),
        EntryKind::Text {
            text,
            streaming: false,
        } => text.trim().is_empty(),
        _ => false,
    }
}
