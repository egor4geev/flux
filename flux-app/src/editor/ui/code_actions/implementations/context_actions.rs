use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, DismissEvent, EventEmitter, FocusHandle, Focusable,
    KeyDownEvent, Render, SharedString, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::base::{motion, popup};
use crate::editor::model::code_actions::{Group, Row, RowAction, is_divided, matches, sort_rows};
use crate::editor::ui::code_actions::{
    Confirm, ContextActions, Dismiss, SelectNext, SelectPrevious, run_action,
};
use crate::i18n::{tr, trf};

const ROW_HEIGHT: f32 = 28.;

const MIN_WIDTH: f32 = 280.;

const MAX_WIDTH: f32 = 560.;

const MAX_VISIBLE_ROWS: usize = 14;

/// Inset of the rows from the popup edge, as the context menu's.
const PADDING: f32 = 5.;

/// The line between Claude's rows and the servers': 1 px and its margins (`my_1`).
const DIVIDER_HEIGHT: f32 = 9.;

impl EventEmitter<DismissEvent> for ContextActions {}

impl Focusable for ContextActions {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ContextActions {
    /// A server answered: its rows join, in their group, fading in; the popup's height glides to
    /// them. The selection stays on the first row until the user moves it — then on its action,
    /// wherever the new rows push it.
    pub(in crate::editor::ui::code_actions) fn add(
        &mut self,
        rows: Vec<Row>,
        cx: &mut Context<Self>,
    ) {
        let height = self.shown_height();
        let chosen = self
            .moved
            .then(|| self.visible().get(self.selected).copied())
            .flatten();
        self.pending = self.pending.saturating_sub(1);
        let arrived = motion::enabled().then(Instant::now);
        self.rows
            .extend(rows.into_iter().map(|row| Row { arrived, ..row }));
        let order = sort_rows(&mut self.rows);
        let visible = self.visible();
        let chosen = chosen
            .and_then(|old| order.iter().position(|&index| index == old))
            .and_then(|index| visible.iter().position(|&shown| shown == index));
        self.selected = match chosen {
            Some(position) => position,
            None => self.selected.min(visible.len().saturating_sub(1)),
        };
        if motion::enabled() && height != self.body_height(&visible) {
            self.grown = Some((height, Instant::now()));
        }
        cx.notify();
    }

    /// What the status line says: loading, or why there is nothing from the servers.
    fn status(&self, visible: &[usize]) -> Option<SharedString> {
        if self.pending > 0 {
            Some(tr("Loading…").into())
        } else if !self.rows.iter().any(|row| row.group != Group::Claude) {
            Some(
                self.waiting
                    .clone()
                    .unwrap_or_else(|| tr("No actions here").into()),
            )
        } else if visible.is_empty() {
            Some(tr("No matches").into())
        } else {
            None
        }
    }

    /// The height of the status line and the rows under it as drawn — what glides when an answer
    /// changes it.
    fn body_height(&self, visible: &[usize]) -> f32 {
        let status = if self.status(visible).is_some() {
            ROW_HEIGHT
        } else {
            0.
        };
        let mut rows = 0.;
        let mut previous: Option<Group> = None;
        for &index in visible {
            let group = self.rows[index].group;
            if previous.is_some_and(|previous| is_divided(previous, group)) {
                rows += DIVIDER_HEIGHT;
            }
            previous = Some(group);
            rows += ROW_HEIGHT;
        }
        status + rows.min(ROW_HEIGHT * MAX_VISIBLE_ROWS as f32)
    }

    /// The body's height now: on its way from where it was before the last answer, or as its
    /// rows say.
    fn shown_height(&self) -> f32 {
        let target = self.body_height(&self.visible());
        match self.grown {
            Some((from, since)) => {
                motion::lerp(from, target, motion::progress(since, motion::SMOOTH))
            }
            None => target,
        }
    }

    /// The rows the query lets through, by index.
    fn visible(&self) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| matches(&row.title, &self.query))
            .map(|(index, _)| index)
            .collect()
    }

    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        let count = self.visible().len();
        if count > 0 {
            self.selected = (self.selected + 1) % count;
            self.moved = true;
            cx.notify();
        }
    }

    fn select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        let count = self.visible().len();
        if count > 0 {
            self.selected = (self.selected + count - 1) % count;
            self.moved = true;
            cx.notify();
        }
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(&index) = self.visible().get(self.selected) {
            self.run(index, window, cx);
        }
    }

    /// Speed search: printable keys narrow the list, Backspace widens it.
    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = &keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.function {
            return;
        }
        // Typing narrows the list at once (no glide on the path of input), the highlight on its
        // first row.
        if keystroke.key == "backspace" {
            if self.query.pop().is_some() {
                self.selected = 0;
                self.moved = false;
                self.grown = None;
                cx.notify();
            }
            cx.stop_propagation();
            return;
        }
        let Some(typed) = keystroke.key_char.as_deref() else {
            return;
        };
        if typed.chars().any(char::is_control) || typed.is_empty() {
            return;
        }
        self.query.push_str(typed);
        self.selected = 0;
        self.moved = false;
        self.grown = None;
        cx.stop_propagation();
        cx.notify();
    }

    /// Applies a row: the popup closes, the keyboard goes back to the editor, then the action runs.
    fn run(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        if let Some(reason) = &row.disabled {
            let message = trf("Not available: {0}", &[reason]);
            self.workspace
                .update(cx, |workspace, cx| {
                    workspace.show_message(message.into(), cx)
                })
                .ok();
            return;
        }
        if let Some(focus) = &self.previous_focus {
            window.focus(focus);
        }
        cx.emit(DismissEvent);
        match &row.action {
            RowAction::Dispatch(action) => window.dispatch_action(action.boxed_clone(), cx),
            RowAction::Lsp { server, item } => {
                let (server, item) = (server.clone(), (**item).clone());
                self.workspace
                    .update(cx, |workspace, cx| run_action(workspace, server, item, cx))
                    .ok();
            }
        }
    }
}

impl Render for ContextActions {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let visible = self.visible();
        let selected = self.selected.min(visible.len().saturating_sub(1));
        let mut items: Vec<AnyElement> = Vec::new();
        let mut previous: Option<&Row> = None;
        for (position, &index) in visible.iter().enumerate() {
            let row = &self.rows[index];
            // Rows that came after the popup opened fade in.
            let fade = |arrived: Option<Instant>| {
                arrived.map(|since| motion::animate(since, motion::FADE, window))
            };
            // A thin line between Claude and the servers' actions, as JetBrains separates groups;
            // it comes with the servers' rows.
            if let Some(above) = previous.filter(|above| is_divided(above.group, row.group)) {
                let divider = ui::divider(ui).mx_1p5().my_1();
                let divider = match fade(above.arrived.or(row.arrived)) {
                    Some(opacity) => divider.opacity(opacity),
                    None => divider,
                };
                items.push(divider.into_any_element());
            }
            previous = Some(row);
            let fade = fade(row.arrived);
            let (glyph, color) = match row.group {
                Group::PreferredFix | Group::QuickFix => (IconName::Bulb, ui.error),
                Group::Claude => match crate::base::agent_registry::default_enabled_factory(cx) {
                    Some(factory) => {
                        let desc = factory.descriptor();
                        (
                            crate::base::icons::agent_icon_name(&desc.icon),
                            crate::base::icons::agent_brand_color(desc, ui),
                        )
                    }
                    None => (IconName::Agents, ui.text_muted),
                },
                _ => (IconName::Bulb, ui.warning),
            };
            let enabled = row.disabled.is_none();
            let is_selected = position == selected;
            items.push(
                div()
                    .id(index)
                    .h(px(ROW_HEIGHT))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(RADIUS_SM))
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .text_color(if enabled {
                        ui.foreground
                    } else {
                        ui.text_disabled
                    })
                    .when(is_selected, |row| row.bg(ui.list_selected))
                    .when(!is_selected, |row| row.hover(|style| style.bg(ui.hover)))
                    .when_some(fade, |row, opacity| row.opacity(opacity))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.run(index, window, cx)
                    }))
                    .child(crate::base::icons::glyph(
                        glyph,
                        if enabled { color } else { ui.text_disabled },
                        14.,
                    ))
                    .child(div().flex_1().min_w_0().truncate().child(row.title.clone()))
                    .children(row.disabled.clone().map(|reason| {
                        div()
                            .flex_none()
                            .max_w(px(220.))
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(reason)
                    }))
                    .into_any_element(),
            );
        }
        let status = self.status(&visible);
        // While an answer's rows come in, the body's height glides to them; then it is its own.
        let height = match self.grown {
            Some((from, since)) if motion::running(since, motion::SMOOTH) => {
                let target = self.body_height(&visible);
                Some(motion::lerp(
                    from,
                    target,
                    motion::animate(since, motion::SMOOTH, window),
                ))
            }
            _ => None,
        };
        popup::panel(ui)
            .key_context("ContextActions")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_key_down(cx.listener(Self::key_down))
            .min_w(px(MIN_WIDTH))
            .max_w(px(MAX_WIDTH))
            .p(px(PADDING))
            .flex()
            .flex_col()
            .when(!self.query.is_empty(), |panel| {
                panel.child(
                    div()
                        .h(px(ROW_HEIGHT - 4.))
                        .px_2()
                        .mb_1()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .rounded(px(RADIUS_SM))
                        .bg(ui.input_background)
                        .text_size(px(theme::TEXT_SM))
                        .child(icon(IconName::Search, ui.dim).size(px(12.)))
                        .child(self.query.clone()),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .when_some(height, |body, height| body.h(px(height)).overflow_hidden())
                    // Loading, or why there is nothing from the servers: above Claude's rows.
                    .when_some(status, |body, status| {
                        body.child(
                            div()
                                .flex_none()
                                .h(px(ROW_HEIGHT))
                                .px_2()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_color(ui.dim)
                                .child(icon(IconName::Bulb, ui.text_disabled).size(px(14.)))
                                .child(status),
                        )
                    })
                    .child(
                        div()
                            .id("context-actions-rows")
                            .flex_none()
                            .max_h(px(ROW_HEIGHT * MAX_VISIBLE_ROWS as f32))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .children(items),
                    ),
            )
    }
}
