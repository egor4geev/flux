//! The panel's header: the tabs of the runs, how the one in front is doing and what can be done
//! with it. When there is little room, the tabs scroll and the words go; the buttons stay.

use flux_run::{TestCounts, TestStatus};
use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, Context, FontWeight, Hsla, MouseButton,
    MouseDownEvent, MouseUpEvent, Pixels, Window, canvas, div, px, relative,
};

use super::labels::{run_state, run_time, running_time};
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::motion::{self, TransitionExt};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::run::actions::{HidePanel, RestartActive, StopActive};
use crate::run::api::RunPanelEvent;
use crate::run::model::tabs::RunTab;
use crate::run::ui::panel::RunPanel;

const HEADER_HEIGHT: f32 = 38.;

/// A longer name of a run is cut; it is whole in the tooltip. The second — without room for more
/// than the buttons.
const NAME_WIDTH: f32 = 180.;
const SHORT_NAME_WIDTH: f32 = 64.;

/// The strip that runs along the header while it isn't known how many tests there are.
const RUNNING_STRIP: f32 = 0.28;
const RUNNING_TIME: std::time::Duration = std::time::Duration::from_millis(1400);

impl RunPanel {
    pub(in crate::run::ui::panel) fn render_header(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let active = self.tabs.active();
        let front = active.map(|tab| tab.id);
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| self.render_tab(tab, front == Some(tab.id), cx))
            .collect();
        let title = tabs.is_empty().then(|| {
            div()
                .pl(px(5.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon(IconName::Flask, ui.text_muted).size(px(15.)))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(tr("Run & Tests")),
                )
        });
        div()
            .relative()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(6.))
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.foreground)
            .child(self.measure(cx))
            .children(title)
            .child(
                div()
                    .id("run-tabs")
                    .flex_initial()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .overflow_x_scroll()
                    .track_scroll(&self.tabs_scroll)
                    .children(tabs),
            )
            .child(div().flex_1())
            .children(active.map(|tab| self.render_actions(tab, cx)))
            .child(
                ui::icon_button("run-hide", IconName::Close, ui)
                    .tooltip(ui::tooltip(
                        tr("Hide Panel"),
                        ui::shortcut_for(&HidePanel, cx),
                    ))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(RunPanelEvent::Hide))),
            )
            .children(active.and_then(|tab| render_progress(tab, ui)))
    }

    /// Notes the panel's width: another one draws the panel once more.
    fn measure(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (width, panel) = (self.width.clone(), cx.weak_entity());
        let measure = move |bounds: Bounds<Pixels>, _: &mut Window, cx: &mut App| {
            let now = f32::from(bounds.size.width);
            if width.replace(now) == now {
                return;
            }
            let panel = panel.clone();
            cx.defer(move |cx| {
                panel
                    .update(cx, |this, cx| {
                        this.tab_in_sight = None;
                        cx.notify();
                    })
                    .ok();
            });
        };
        canvas(measure, |_, _, _, _| {}).absolute().inset_0()
    }

    fn render_tab(&self, tab: &RunTab, front: bool, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let id = tab.id;
        let config = &tab.request.config;
        let glyph = match tab.is_test() {
            true => IconName::Flask,
            false => IconName::Play,
        };
        let about = format!("{} · {} · {}", config.name, config.command, run_state(tab));
        let color = if front { ui.foreground } else { ui.text_muted };
        let of_agent = tab.request.by.agent().is_some();
        div()
            .id(("run-tab", id as usize))
            .h(px(26.))
            .pl(px(9.))
            .pr(px(4.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .rounded(px(7.))
            .border_1()
            .border_color(if front {
                ui.divider
            } else {
                gpui::transparent_black()
            })
            .cursor_pointer()
            .text_color(color)
            .when(front, |tab| tab.bg(ui.pressed))
            .when(!front, |tab| tab.hover(|tab| tab.bg(ui.hover)))
            .tooltip(ui::tooltip(about, None))
            .on_mouse_down(MouseButton::Left, ui::keep_focus)
            .on_click(cx.listener(move |this, _, _, cx| this.activate(id, cx)))
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| this.close(id, window, cx)),
            )
            .when(of_agent, |tab| {
                tab.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        // The panel under the tab would take the keyboard from the menu.
                        window.prevent_default();
                        cx.stop_propagation();
                        this.open_agent_menu(id, event.position, window, cx)
                    }),
                )
            })
            .child(icon(glyph, color).flex_none().size(px(13.)))
            .children(self.render_agent_mark(tab, cx))
            .child(
                div()
                    .max_w(px(match self.fit().counts {
                        true => NAME_WIDTH,
                        false => SHORT_NAME_WIDTH,
                    }))
                    .truncate()
                    .child(config.name.clone()),
            )
            .child(state_dot(tab, ui))
            .child(
                div()
                    .id(("run-tab-close", id as usize))
                    .size(px(16.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .hover(|cross| cross.bg(ui.hover))
                    .child(icon(IconName::Close, ui.text_muted).size(px(10.)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.close(id, window, cx)
                    })),
            )
            .into_any_element()
    }

    /// How the run in front is doing, and what can be done with it.
    fn render_actions(&self, tab: &RunTab, cx: &Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let (id, fit) = (tab.id, self.fit());
        let run = tab.tests.as_ref();
        let counts = run.map(|run| run.counts());
        let failed = run.filter(|run| !tab.is_active() && run.can_rerun_failed());
        let failed = failed.map(|run| run.counts().failed);
        let rerun = failed.map(|count| {
            let button = match fit.columns {
                true => {
                    ui::text_icon_button("run-failed", IconName::Refresh, tr("Rerun Failed"), ui)
                        .h(px(24.))
                        .text_size(px(11.5))
                }
                // Not to be taken for the button that restarts all of them.
                false => ui::icon_button("run-failed", IconName::Refresh, ui)
                    .w_auto()
                    .px(px(6.))
                    .gap(px(4.))
                    .text_size(px(11.5))
                    .text_color(ui.error)
                    .tooltip(ui::tooltip(tr("Rerun Failed"), None))
                    .child(count.to_string()),
            };
            button.on_click(cx.listener(move |this, _, _, cx| this.rerun_failed(id, cx)))
        });
        let last = match tab.is_active() {
            true => ui::icon_button("run-stop", IconName::Stop, ui)
                .tooltip(ui::tooltip(tr("Stop"), ui::shortcut_for(&StopActive, cx)))
                .on_click(cx.listener(move |this, _, _, cx| this.stop(id, cx))),
            false => ui::icon_button("run-again", IconName::Refresh, ui)
                .tooltip(ui::tooltip(
                    tr("Restart"),
                    ui::shortcut_for(&RestartActive, cx),
                ))
                .on_click(cx.listener(move |this, _, _, cx| this.restart(id, cx))),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .children(
                counts
                    .filter(|_| fit.counts)
                    .and_then(|counts| render_summary(tab, counts, fit.details, ui)),
            )
            .children(rerun)
            .child(last)
            .into_any_element()
    }
}

fn state_dot(tab: &RunTab, ui: UiColors) -> AnyElement {
    let color = match tab {
        _ if tab.is_active() => {
            return ui::pulse_dot(("run-tab-dot", tab.id as usize), 6., ui.accent);
        }
        _ if tab.is_failed() => ui.error,
        _ if tab.is_stopped() || tab.is_skipped() => ui.text_muted,
        _ => ui.success,
    };
    div()
        .flex_none()
        .size(px(6.))
        .rounded_full()
        .bg(color)
        .into_any_element()
}

/// `✓ 11 ✕ 2 ⊘ 1 · 0.44 s`; without room for the details, only what passed and failed.
fn render_summary(
    tab: &RunTab,
    counts: TestCounts,
    details: bool,
    ui: UiColors,
) -> Option<AnyElement> {
    let part = |sign: &str, count: usize, color: Hsla| {
        (count > 0).then(|| div().text_color(color).child(format!("{sign} {count}")))
    };
    let time = match tab.is_active() {
        true => running_time(tab.time()),
        false => run_time(tab.time()),
    };
    let any = counts.finished() > 0;
    let skipped = details.then(|| part("⊘", counts.skipped, ui.text_muted));
    let time = details.then(|| {
        let sign = if any { "· " } else { "" };
        div()
            .text_color(ui.text_muted)
            .child(format!("{sign}{time}"))
    });
    if !any && time.is_none() {
        return None;
    }
    let summary = div()
        .flex_none()
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(6.))
        .bg(ui.hover)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .children(part("✓", counts.passed, ui.success))
        .children(part("✕", counts.failed, ui.error))
        .children(skipped.flatten())
        .children(time);
    Some(summary.into_any_element())
}

/// The line at the bottom of the header while tests run: how many have ended, or, when it isn't
/// known how many there are, only that they run.
fn render_progress(tab: &RunTab, ui: UiColors) -> Option<AnyElement> {
    let run = tab.tests.as_ref().filter(|_| tab.is_active())?;
    let counts = run.counts();
    let failed = counts.status() == Some(TestStatus::Failed);
    let color = if failed { ui.error } else { ui.accent };
    let bar = div().absolute().top_0().h_full().bg(color);
    let bar = match run.planned().filter(|planned| *planned > 0) {
        Some(planned) => {
            let share = (counts.finished() as f32 / planned as f32).min(1.);
            bar.left_0()
                .with_transition(
                    ("run-progress", tab.id as usize),
                    share,
                    motion::SMOOTH,
                    |bar, share| bar.w(relative(share)),
                )
                .into_any_element()
        }
        None if motion::enabled() => bar
            .w(relative(RUNNING_STRIP))
            .with_animation(
                ("run-progress-strip", tab.id as usize),
                Animation::new(RUNNING_TIME).repeat(),
                |bar, t| bar.left(relative(t * (1. + RUNNING_STRIP) - RUNNING_STRIP)),
            )
            .into_any_element(),
        None => bar.left_0().w_full().opacity(0.5).into_any_element(),
    };
    let line = div()
        .absolute()
        .bottom(px(-1.))
        .left_0()
        .right_0()
        .h(px(2.))
        .overflow_hidden()
        .child(bar);
    Some(line.into_any_element())
}
