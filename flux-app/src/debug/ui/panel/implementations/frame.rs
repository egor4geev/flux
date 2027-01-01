//! The panel's frame: the bar, and under it two columns — the calls or the breakpoints, the values
//! or the console. A narrow panel shows one of the four at a time.

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, CursorStyle, Div, DragMoveEvent, Focusable, MouseButton,
    Render, Window, div, px,
};

use super::debug_panel::SHARE;
use super::stack_view::place;
use crate::base::components as ui;
use crate::base::context_menu::ContextMenu;
use crate::base::icons::{IconName, icon};
use crate::base::input::single_line;
use crate::base::theme::{self, Theme};
use crate::debug::Pace;
use crate::debug::actions as keys;
use crate::debug::api::DebugPanelEvent;
use crate::debug::ui::panel::{DebugPanel, DraggedColumnsEdge, Pane, PanelFit};
use crate::i18n::{tr, trf};
use crate::terminal::actions as terminal;

/// What was there before the program went on.
const PALE: f32 = 0.45;

impl DebugPanel {
    /// Nothing but the console has something to show: the program is being built, or it wasn't.
    fn only_console(&self, cx: &Context<Self>) -> bool {
        let session = self.debugger.read(cx).session();
        let printed = session.is_some_and(|it| !it.console().lines().is_empty());
        printed && (self.is_starting(cx) || self.failure(cx).is_some())
    }

    /// Brings what is drawn up to the session: the texts on the screens, the focus.
    fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.width.get() == 0. {
            self.width.set(f32::from(window.viewport_size().width));
        }
        if self.only_console(cx) || self.shows(Pane::Console) {
            self.write_console(window, cx);
        }
        self.write_words(window, cx);
        let session = self.debugger.read(cx).session();
        let exception = session.and_then(|session| session.exception());
        let exception = exception.unwrap_or_default();
        // The field has it in one line.
        if self.exception.read(cx).text() != single_line(&exception) {
            self.exception.update(cx, |line, cx| {
                line.begin_with(&exception, cx);
                // A narrow window shows the beginning of a longer one.
                line.select_range(0..0, cx);
            });
        }
        self.keep_focus(window, cx);
    }

    /// A part that has left the screen gives the keyboard to one that is there.
    fn keep_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            return;
        }
        let shown = self.parts(cx);
        let all = [
            self.stack.focus.clone(),
            self.values.focus.clone(),
            self.values.add.focus_handle(cx),
            self.breakpoints.focus_handle(cx),
            self.console.question.focus_handle(cx),
        ];
        let gone =
            |part: &gpui::FocusHandle| part.contains_focused(window, cx) && !shown.contains(part);
        let idle = self.focus_handle.is_focused(window) && !shown.is_empty();
        if idle || all.iter().any(gone) {
            let panel = cx.weak_entity();
            window.defer(cx, move |window, cx| {
                panel.update(cx, |panel, cx| panel.focus(window, cx)).ok();
            });
        }
    }

    fn render_body(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if self.debugger.read(cx).session().is_none() {
            return self.render_idle(cx);
        }
        let failure = self.failure(cx);
        if self.only_console(cx) {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .children(failure.map(|failure| self.render_failure_line(&failure, cx)))
                .child(div().flex_1().min_h_0().child(self.render_console(cx)))
                .into_any_element();
        }
        if let Some(failure) = failure {
            return self.render_failure(&failure, window, cx);
        }
        if self.is_starting(cx) {
            return self.render_starting(cx);
        }
        let ui = Theme::ui(cx);
        if !self.fit().columns {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .child(self.render_tabs(None, cx))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(self.render_pane(self.panes.single, cx)),
                )
                .into_any_element();
        }
        let width = PanelFit::left_width(self.width.get(), self.share);
        div()
            .relative()
            .size_full()
            .flex()
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedColumnsEdge>, _, cx| {
                    let width = f32::from(event.bounds.size.width).max(1.);
                    let at = f32::from(event.event.position.x - event.bounds.left());
                    this.share = PanelFit::left_width(width, at / width) / width;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(width))
                    .h_full()
                    .flex()
                    .flex_col()
                    .border_r_1()
                    .border_color(ui.divider)
                    .child(self.render_tabs(Some(true), cx))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(self.render_pane(self.panes.left, cx)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(self.render_tabs(Some(false), cx))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(self.render_pane(self.panes.right, cx)),
                    ),
            )
            .child(self.render_edge(width, cx))
            .into_any_element()
    }

    fn render_pane(&self, pane: Pane, cx: &mut Context<Self>) -> AnyElement {
        let session = self.debugger.read(cx).session();
        let pale = session.is_some_and(|session| session.pace() == Pace::Pale);
        let content = match pane {
            Pane::Stack => self.render_stack(cx),
            Pane::Values => self.render_values(cx),
            Pane::Breakpoints => return self.render_breakpoints(cx),
            Pane::Console => return self.render_console(cx),
        };
        div()
            .size_full()
            .when(pale, |part| part.opacity(PALE))
            .child(content)
            .into_any_element()
    }

    /// The tabs over a column: `Some(true)` — the left one; `None` — over the only one.
    fn render_tabs(&self, left: Option<bool>, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let (id, tabs, chosen, panes): (_, _, _, &'static [Pane]) = match left {
            Some(true) => (
                "debug-left",
                &self.left_tabs,
                self.panes.left,
                &[Pane::Stack, Pane::Breakpoints],
            ),
            Some(false) => (
                "debug-right",
                &self.right_tabs,
                self.panes.right,
                &[Pane::Values, Pane::Console],
            ),
            None => (
                "debug-part",
                &self.single_tabs,
                self.panes.single,
                &[Pane::Values, Pane::Stack, Pane::Breakpoints, Pane::Console],
            ),
        };
        let debugger = self.debugger.read(cx);
        let count = debugger.breakpoints().all().len();
        let parts = panes.iter().map(|pane| {
            let name = match pane {
                Pane::Values => tr("Variables").to_string(),
                Pane::Stack => tr("Stack").to_string(),
                Pane::Breakpoints => trf("Breakpoints ({0})", &[&count]),
                Pane::Console => tr("Console").to_string(),
            };
            div().px(px(8.)).child(name).into_any_element()
        });
        let parts: Vec<_> = parts.collect();
        let chosen = panes.iter().position(|pane| *pane == chosen).unwrap_or(0);
        let frame = debugger
            .session()
            .filter(|session| session.looks_standing())
            .and_then(|session| session.frame())
            .filter(|_| left != Some(true));
        let panel = cx.weak_entity();
        let choose = move |index: usize, window: &mut Window, cx: &mut gpui::App| {
            panel
                .update(cx, |this, cx| this.choose(panes[index], window, cx))
                .ok();
        };
        div()
            .flex_none()
            .h(px(32.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .border_b_1()
            .border_color(ui.divider)
            .on_mouse_down(MouseButton::Left, ui::keep_focus)
            .child(
                tabs.control(id, chosen, 22., parts, choose, ui)
                    .text_size(px(11.5)),
            )
            .child(div().flex_1())
            .children(frame.map(|frame| {
                div()
                    .flex_initial()
                    .min_w_0()
                    .truncate()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(place(&frame))
            }))
            .into_any_element()
    }

    fn render_edge(&self, left: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let id = "debug-columns-edge";
        let ui = Theme::ui(cx);
        let dragged = cx.has_active_drag();
        div()
            .id(id)
            .group(id)
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(left - ui::GAP / 2.))
            .w(px(ui::GAP))
            .flex()
            .justify_center()
            .cursor(CursorStyle::ResizeLeftRight)
            .on_mouse_down(MouseButton::Left, ui::keep_focus)
            .on_drag(DraggedColumnsEdge, |_, _, _, cx| {
                cx.new(|_| DraggedColumnsEdge)
            })
            .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    this.share = SHARE;
                    cx.notify();
                }
            }))
            .child(
                div()
                    .w(px(2.))
                    .h_full()
                    .bg(ui.focus_border)
                    .opacity(0.)
                    .when(!dragged, |line| {
                        line.group_hover(id, |style| style.opacity(1.))
                    }),
            )
    }

    /// The text of the exception the program stands at.
    fn render_exception(&self, cx: &Context<Self>) -> Option<Div> {
        if self.exception.read(cx).is_empty() {
            return None;
        }
        let ui = Theme::ui(cx);
        Some(
            div()
                .flex_none()
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(7.))
                .border_b_1()
                .border_color(ui.divider)
                .bg(theme::UiColors::tint(ui.error, 0.08))
                .child(icon(IconName::Warning, ui.error).flex_none().size(px(13.)))
                .child(div().flex_1().min_w_0().child(self.exception.clone())),
        )
    }

    /// The project's own debuggers can't be read; the others work.
    fn render_adapters_error(&self, cx: &Context<Self>) -> Option<Div> {
        let error = self.debugger.read(cx).adapters_error()?.to_string();
        // The failure itself says it.
        if self.failure(cx).is_some() {
            return None;
        }
        let ui = Theme::ui(cx);
        Some(
            div()
                .flex_none()
                .px(px(10.))
                .py(px(5.))
                .flex()
                .items_center()
                .gap(px(7.))
                .border_b_1()
                .border_color(ui.divider)
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_soft)
                .child(
                    icon(IconName::Warning, ui.warning)
                        .flex_none()
                        .size(px(13.)),
                )
                .child(
                    div()
                        .id("debug-adapters-error")
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .tooltip(ui::tooltip(error.clone(), None))
                        .child(trf(
                            "Debuggers from .flux/debug.toml aren’t available: {0}",
                            &[&error.lines().next().unwrap_or_default()],
                        )),
                )
                .child(
                    ui::text_button(
                        "debug-open-settings",
                        tr("Open .flux/debug.toml"),
                        false,
                        ui,
                    )
                    .h(px(22.))
                    .text_size(px(11.5))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DebugPanelEvent::OpenSettings))),
                ),
        )
    }

    fn actions(root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(
            cx.listener(|_, _: &keys::FocusEditor, _, cx| cx.emit(DebugPanelEvent::FocusEditor)),
        )
        .on_action(cx.listener(|_, _: &keys::HidePanel, _, cx| cx.emit(DebugPanelEvent::Hide)))
        .on_action(cx.listener(|_, _: &terminal::HidePanel, _, cx| cx.emit(DebugPanelEvent::Hide)))
        .on_action(
            cx.listener(|this, _: &keys::NextPart, window, cx| this.next_part(false, window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &keys::PreviousPart, window, cx| {
                this.next_part(true, window, cx)
            }),
        )
        .on_action(cx.listener(|this, _: &terminal::Clear, _, cx| this.clear_console(cx)))
        .on_action(
            cx.listener(|this, _: &keys::EarlierQuestion, _, cx| this.ask_like_before(true, cx)),
        )
        .on_action(
            cx.listener(|this, _: &keys::LaterQuestion, _, cx| this.ask_like_before(false, cx)),
        )
    }
}

impl Render for DebugPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.resizing &= cx.has_active_drag();
        self.prepare(window, cx);
        let window_height = f32::from(window.viewport_size().height);
        let max_height = ui::BottomIslandHeight::most_beside_code(window_height);
        let height = self.height.get_within(max_height);
        let height_cell = self.height.clone();
        let center = ui::resize_handle_center(ui::style(cx));
        let body = self.render_body(window, cx);
        let root = div()
            .key_context("DebugPanel")
            .track_focus(&self.focus_handle)
            .relative()
            .w_full()
            .h(px(height))
            .flex()
            .flex_col()
            .text_size(px(theme::TEXT_SM))
            .on_drag_move(cx.listener(
                move |this, event: &DragMoveEvent<ui::DraggedBottomIslandEdge>, _, cx| {
                    let height = f32::from(event.bounds.bottom() - event.event.position.y);
                    height_cell.set_within(height - center, max_height);
                    this.resizing = true;
                    cx.notify();
                },
            ))
            .child(self.render_bar(cx))
            .children(self.render_adapters_error(cx))
            .children(self.render_exception(cx))
            .child(div().flex_1().min_h_0().overflow_hidden().child(body))
            .child(ui::bottom_island_resize_handle(
                "debug-resize",
                self.resizing,
                center,
                Theme::ui(cx),
            ))
            .child(ContextMenu::slot(
                "debug-value-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ));
        Self::list_actions(Self::actions(root, cx), cx)
    }
}
