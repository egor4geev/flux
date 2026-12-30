//! The panel's frame: the runs in its header with what can be done with the one in front, and under
//! it the output, with the tests beside it.

use flux_run::TestRun;
use gpui::prelude::*;
use gpui::{AnyElement, Context, DragMoveEvent, Render, Window, div, px};

use crate::base::components as ui;
use crate::base::i18n::tr;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme};
use crate::run::actions::{FocusEditor, HidePanel, RestartActive, StopActive, TogglePanel};
use crate::run::api::RunPanelEvent;
use crate::run::model::launching::explain;
use crate::run::model::tabs::RunTab;
use crate::run::ui::panel::RunPanel;
use crate::terminal::actions as terminal;

const HEADER_HEIGHT: f32 = 38.;

/// The tests have this much of the panel's width.
const LIST_SHARE: f32 = 0.39;

impl RunPanel {
    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let active = self.tabs.active();
        let front = active.map(|tab| tab.id);
        let tabs = self.tabs.iter().map(|tab| {
            let id = tab.id;
            let color = match tab {
                _ if tab.is_active() => ui.accent,
                _ if tab.is_failed() => ui.error,
                _ if tab.is_stopped() => ui.text_muted,
                _ => ui.success,
            };
            div()
                .id(("run-tab", id as usize))
                .h(px(26.))
                .px(px(9.))
                .flex()
                .flex_none()
                .items_center()
                .gap_1p5()
                .rounded(px(ui::RADIUS_SM))
                .when(front == Some(id), |tab| tab.bg(ui.list_selected))
                .hover(|tab| tab.bg(ui.hover))
                .child(div().size(px(6.)).rounded_full().bg(color))
                .child(tab.request.config.name.clone())
                .on_click(cx.listener(move |this, _, _, cx| this.activate(id, cx)))
                .child(
                    ui::icon_button(("run-tab-close", id as usize), IconName::Close, ui).on_click(
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.close(id, window, cx)
                        }),
                    ),
                )
        });
        let tabs: Vec<_> = tabs.collect();
        div()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .pl(px(14.))
            .pr(px(9.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(theme::TEXT_SM))
            .child(icon(IconName::Flask, ui.text_muted).size(px(15.)))
            .children(tabs)
            .child(div().flex_1())
            .children(active.map(|tab| self.render_actions(tab, cx)))
            .child(
                ui::icon_button("run-hide", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Hide"), ui::shortcut_for(&TogglePanel, cx)))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(RunPanelEvent::Hide))),
            )
    }

    /// What can be done with the run in front.
    fn render_actions(&self, tab: &RunTab, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let id = tab.id;
        let failed = tab.tests.as_ref().is_some_and(|run| run.can_rerun_failed());
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .when(!tab.is_active() && failed, |actions| {
                actions.child(
                    ui::text_button("run-failed", tr("Rerun Failed"), false, ui)
                        .on_click(cx.listener(move |this, _, _, cx| this.rerun_failed(id, cx))),
                )
            })
            .child(
                ui::icon_button("run-again", IconName::Refresh, ui)
                    .tooltip(ui::tooltip(
                        tr("Restart"),
                        ui::shortcut_for(&RestartActive, cx),
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| this.restart(id, cx))),
            )
            .when(tab.is_active(), |actions| {
                actions.child(
                    ui::icon_button("run-stop", IconName::Stop, ui)
                        .tooltip(ui::tooltip(tr("Stop"), ui::shortcut_for(&StopActive, cx)))
                        .on_click(cx.listener(move |this, _, _, cx| this.stop(id, cx))),
                )
            })
            .into_any_element()
    }

    fn render_body(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(tab) = self.tabs.active() else {
            let hint = tr(
                "Click ▶ next to a test in the editor or launch the workspace test target from the Run toolbar.",
            );
            return ui::empty_state(IconName::Flask, tr("No test runs yet"), hint, ui)
                .into_any_element();
        };
        if let flux_run::RunState::Failed { error } = &tab.state {
            let config = tab.request.config.clone();
            return div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(ui::notice(ui::NoticeKind::Error, explain(error), ui))
                .child(
                    ui::text_button("run-configure", tr("Edit configuration…"), false, ui)
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(RunPanelEvent::Configure(Box::new(config.clone())))
                        })),
                )
                .into_any_element();
        }
        let output = self.bodies.get(&tab.id).map(|body| body.view.clone());
        let list = tab
            .tests
            .as_ref()
            .map(|run: &TestRun| self.render_tests(tab, run, window, cx));
        div()
            .size_full()
            .flex()
            .children(list.map(|list| {
                div()
                    .flex_none()
                    .w(gpui::relative(LIST_SHARE))
                    .h_full()
                    .border_r_1()
                    .border_color(ui.divider)
                    .child(list)
            }))
            .child(div().flex_1().min_w_0().h_full().children(output))
            .into_any_element()
    }

    fn actions(root: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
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

impl Render for RunPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.resizing &= cx.has_active_drag();
        let max_height =
            f32::from(window.viewport_size().height) * ui::BottomIslandHeight::MAX_SHARE;
        let height = self.height.get_within(max_height);
        let height_cell = self.height.clone();
        let center = ui::resize_handle_center(ui::style(cx));
        let body = self.render_body(window, cx);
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
            ));
        Self::actions(root, cx)
    }
}
