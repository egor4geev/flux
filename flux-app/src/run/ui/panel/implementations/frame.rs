//! The panel's frame: the header, and under it the list of tests with the output — side by side, or
//! in turns when the panel is narrow.

use flux_run::RunState;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, DragMoveEvent, MouseButton, Render, Window, div, px};

use super::choosing::has_list;
use crate::base::components as ui;
use crate::base::context_menu::ContextMenu;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::i18n::{tr, trf};
use crate::run::actions::{FocusEditor, HidePanel, RestartActive};
use crate::run::api::RunPanelEvent;
use crate::run::model::launching::explain;
use crate::run::model::tabs::RunTab;
use crate::run::ui::panel::{DraggedTestsEdge, PanelFit, RunPanel, TestsList};
use crate::terminal::actions as terminal;

/// The empty panel with all its words needs this much, the header included.
const EMPTY_HEIGHT: f32 = 240.;

/// The bar over the output.
const BAR_HEIGHT: f32 = 41.;

impl RunPanel {
    /// Brings what is drawn up to the runs: the lists of the tabs there are, the rows of the one in
    /// front, its tab in sight.
    fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.width.get() == 0. {
            self.width.set(f32::from(window.viewport_size().width));
        }
        let whole_hint = self.fit().whole_hint;
        let tabs = &self.tabs;
        self.lists.retain(|id, _| tabs.get(*id).is_some());
        if let Some(tab) = tabs.active()
            && let Some(run) = &tab.tests
        {
            let list = self
                .lists
                .entry(tab.id)
                .or_insert_with(|| TestsList::new(cx));
            list.hint(whole_hint, cx);
            list.update(run, tab.shown.as_ref(), tab.started_at, self.changes, cx);
            list.follow(tab.shown.as_ref());
        }
        let front = tabs.active().map(|tab| tab.id);
        if self.tab_in_sight != front {
            self.tab_in_sight = front;
            if let Some(index) = tabs.iter().position(|tab| Some(tab.id) == front) {
                self.tabs_scroll.scroll_to_item(index);
            }
        }
        if self.handoff.card.is_some() && self.card().is_none() && self.shows_output() {
            // The test runs again, or another one is on the screen.
            self.handoff.card = None;
        }
        self.keep_focus(window, cx);
        let shown = front.filter(|_| self.shows_output());
        let shown = shown.and_then(|id| self.bodies.get(&id));
        self.drawn = shown.map(|body| body.view.entity_id());
        self.go_to_top(window, cx);
    }

    fn render_body(&self, height: f32, cx: &mut Context<Self>) -> AnyElement {
        let Some(tab) = self.tabs.active() else {
            return self.render_empty(height < EMPTY_HEIGHT, cx);
        };
        if let RunState::Failed { error } = &tab.state {
            return render_not_started(tab, explain(error), cx);
        }
        let output = self.bodies.get(&tab.id).map(|body| body.view.clone());
        let list = self.lists.get(&tab.id).filter(|_| has_list(tab));
        let Some(list) = list else {
            return div().size_full().children(output).into_any_element();
        };
        let silent = tab.shown.as_ref().is_some_and(|test| {
            let output = tab.tests.as_ref().and_then(|run| run.test_output(test));
            output.is_none_or(|output| output.is_empty())
        });
        let ui = Theme::ui(cx);
        let screen = match silent {
            false => div().size_full().children(output),
            true => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(match tab.is_active() {
                    // Some runners print it all at the end.
                    true => tr("No output from the test yet"),
                    false => tr("The test printed nothing"),
                }),
        };
        let card = self.card();
        let output = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_output_bar(tab, cx))
            .child(div().flex_1().min_h_0().child(screen))
            .children(card.map(|card| self.render_card(card, BAR_HEIGHT, cx)));
        if !self.fit().columns {
            let shown = match list.output_in_front {
                true => output.into_any_element(),
                false => self.render_list(tab, list, cx),
            };
            return div()
                .size_full()
                .flex()
                .flex_col()
                .child(self.render_panes(tab, list, cx))
                .child(div().flex_1().min_h_0().child(shown))
                .into_any_element();
        }
        let width = PanelFit::list_width(self.width.get(), self.list_share);
        div()
            .relative()
            .size_full()
            .flex()
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedTestsEdge>, _, cx| {
                    let width = f32::from(event.bounds.size.width).max(1.);
                    let at = f32::from(event.event.position.x - event.bounds.left());
                    this.list_share = PanelFit::list_width(width, at / width) / width;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(width))
                    .h_full()
                    .border_r_1()
                    .border_color(ui.divider)
                    .child(self.render_list(tab, list, cx)),
            )
            .child(div().flex_1().min_w_0().h_full().child(output))
            .child(self.render_list_edge(width, cx))
            .into_any_element()
    }

    /// In a narrow panel: the tests or the output.
    fn render_panes(
        &self,
        tab: &RunTab,
        list: &TestsList,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let id = tab.id;
        let known = tab.tests.as_ref().map_or(0, |run| run.counts().known());
        let tests = match known {
            0 => tr("Tests").to_string(),
            known => trf("Tests ({0})", &[&known]),
        };
        let names = [tests, tr("Output").to_string()];
        let parts = names.map(|name| div().px(px(10.)).child(name).into_any_element());
        let panel = cx.weak_entity();
        let choose = move |index: usize, _: &mut Window, cx: &mut gpui::App| {
            panel
                .update(cx, |this, cx| this.bring_output(id, index == 1, cx))
                .ok();
        };
        let back = list.output_in_front.then(|| {
            ui::quiet_button("run-back", "", ui)
                .h(px(24.))
                .gap(px(5.))
                .text_size(px(theme::TEXT_SM))
                .on_mouse_down(MouseButton::Left, ui::keep_focus)
                .child(icon(IconName::ArrowLeft, ui.text_muted).size(px(13.)))
                .child(tr("Back to tests"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.bring_output(id, false, cx);
                    window.focus(&this.list_focus);
                }))
        });
        div()
            .flex_none()
            .px(px(8.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .border_b_1()
            .border_color(ui.divider)
            .child(
                self.panes
                    .control(
                        "run-pane",
                        usize::from(list.output_in_front),
                        22.,
                        parts,
                        choose,
                        ui,
                    )
                    .flex_none()
                    .text_size(px(11.5)),
            )
            .child(div().flex_1())
            .children(back)
    }

    /// In a `low` panel the hint gives its place to the button.
    fn render_empty(&self, low: bool, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let hint = tr(
            "Click ▶ next to a test in the editor or launch the workspace test target from the Run toolbar.",
        );
        let run = self.project_tests.is_some().then(|| {
            ui::primary_button("run-project-tests", tr("Run workspace tests"), true, ui)
                .on_click(cx.listener(|this, _, _, cx| this.run_project_tests(cx)))
        });
        let hint = if low { "" } else { hint };
        div()
            .id("run-empty")
            .size_full()
            .overflow_y_scroll()
            .child(
                ui::empty_state(IconName::Flask, tr("No test runs yet"), hint, ui)
                    .min_h_full()
                    .py_4()
                    .children(run.map(|run| run.mt_1())),
            )
            .into_any_element()
    }

    fn actions(root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|_, _: &FocusEditor, _, cx| cx.emit(RunPanelEvent::FocusEditor)))
            .on_action(cx.listener(|_, _: &HidePanel, _, cx| cx.emit(RunPanelEvent::Hide)))
            .on_action(
                cx.listener(|_, _: &terminal::HidePanel, _, cx| cx.emit(RunPanelEvent::Hide)),
            )
            // ⌘F2 is the window's: it stops what is in front here first.
            .on_action(cx.listener(|this, _: &RestartActive, _, cx| {
                match this.tabs.active().map(|tab| tab.id) {
                    Some(id) => this.restart(id, cx),
                    None => cx.propagate(),
                }
            }))
            .on_action(cx.listener(|this, _: &terminal::ClosePane, window, cx| {
                if let Some(id) = this.tabs.active().map(|tab| tab.id) {
                    this.close(id, window, cx);
                }
            }))
    }
}

/// The run couldn't start: why, and the way to its configuration.
fn render_not_started(tab: &RunTab, reason: String, cx: &mut Context<RunPanel>) -> AnyElement {
    let ui = Theme::ui(cx);
    let config = tab.request.config.clone();
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .p_4()
        .child(
            div()
                .w_full()
                .max_w(px(520.))
                .child(ui::notice(ui::NoticeKind::Error, reason, ui)),
        )
        .child(
            ui::text_button("run-configure", tr("Edit configuration…"), false, ui).on_click(
                cx.listener(move |_, _, _, cx| {
                    cx.emit(RunPanelEvent::Configure(Box::new(config.clone())))
                }),
            ),
        )
        .into_any_element()
}

impl Render for RunPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.resizing &= cx.has_active_drag();
        self.prepare(window, cx);
        let max_height =
            f32::from(window.viewport_size().height) * ui::BottomIslandHeight::MAX_SHARE;
        let height = self.height.get_within(max_height);
        let height_cell = self.height.clone();
        let center = ui::resize_handle_center(ui::style(cx));
        let body = self.render_body(height, cx);
        let root = div()
            .key_context("RunPanel")
            .track_focus(&self.focus_handle)
            .relative()
            .w_full()
            .h(px(height))
            .flex()
            .flex_col()
            .on_drag_move(cx.listener(
                move |this, event: &DragMoveEvent<ui::DraggedBottomIslandEdge>, _, cx| {
                    let height = f32::from(event.bounds.bottom() - event.event.position.y);
                    height_cell.set_within(height - center, max_height);
                    this.resizing = true;
                    cx.notify();
                },
            ))
            .child(self.render_header(cx))
            .child(div().flex_1().min_h_0().child(body))
            .child(ui::bottom_island_resize_handle(
                "run-resize",
                self.resizing,
                center,
                Theme::ui(cx),
            ))
            .child(ContextMenu::slot(
                "run-test-menu",
                self.menu.as_ref().map(|menu| (&menu.menu, menu.position)),
            ));
        Self::agent_actions(Self::list_actions(Self::actions(root, cx), cx), cx)
    }
}
