use std::time::SystemTime;

use flux_agent::{AgentDescriptor, LimitWindow, RateLimits};
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    KeyDownEvent, Render, Window, div, px,
};

use crate::agents::{self, AgentStore, LimitLevel};
use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{IconName, agent_brand_icon, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::workspace::chrome::LimitsPopover;

const WIDTH: f32 = 330.;

/// The refresh button while an answer is awaited.
const BUSY_OPACITY: f32 = 0.45;

/// The agents whose subscription has limits, among those turned on, with what is known of them.
fn limited(cx: &App) -> Vec<(AgentDescriptor, Option<RateLimits>)> {
    crate::base::agent_registry::enabled_factories(cx)
        .iter()
        .filter(|factory| factory.capabilities().rate_limits)
        .map(|factory| {
            let descriptor = factory.descriptor().clone();
            let limits = agents::limits_for(descriptor.id.as_str(), cx).cloned();
            (descriptor, limits)
        })
        .collect()
}

/// The color of a window as full as `utilization`; `None` — it is fine.
pub(in crate::workspace::chrome) fn level_color(
    utilization: f32,
    ui: UiColors,
) -> Option<gpui::Hsla> {
    match agents::limit_level(utilization) {
        LimitLevel::Normal => None,
        LimitLevel::Warning => Some(ui.warning),
        LimitLevel::Critical => Some(ui.error),
    }
}

/// The window that is used up and starts anew last: until then the agent answers nothing.
fn exhausted(windows: [Option<LimitWindow>; 2]) -> Option<LimitWindow> {
    windows
        .into_iter()
        .flatten()
        .filter(|window| window.utilization >= 1.)
        .max_by_key(|window| window.resets_at)
}

impl EventEmitter<DismissEvent> for LimitsPopover {}

impl Focusable for LimitsPopover {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl LimitsPopover {
    pub(in crate::workspace) fn new(store: Entity<AgentStore>, cx: &mut Context<Self>) -> Self {
        store.update(cx, |store, cx| store.refresh_limits_if_stale(cx));
        Self {
            _subscription: cx.observe(&store, |_, _, cx| cx.notify()),
            store,
            focus_handle: cx.focus_handle(),
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        for (agent, _) in limited(cx) {
            self.store.update(cx, |store, cx| {
                store.refresh_limits_now(agent.id.as_str(), cx)
            });
        }
        cx.notify();
    }

    fn render_agent(
        agent: &AgentDescriptor,
        limits: Option<&RateLimits>,
        now: SystemTime,
        ui: UiColors,
    ) -> Div {
        let windows = limits.map_or([None, None], |limits| [limits.five_hour, limits.seven_day]);
        let known = windows.iter().any(Option::is_some);
        let spent = exhausted(windows);
        div()
            .px_1()
            .py_2()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(agent_brand_icon(agent, 15., ui))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(agent.name.clone()),
                    ),
            )
            .children(
                [tr("5 h"), tr("7 days")]
                    .into_iter()
                    .zip(windows)
                    .filter_map(|(label, window)| Some(limit_line(label, window?, now, ui))),
            )
            .when(!known, |agent| {
                agent.child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .child(tr("No limits received yet")),
                )
            })
            .children(spent.map(|window| {
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.error)
                    .child(trf(
                        "The limit is used up, resets {0}. Messages wait in the message field.",
                        &[&agents::resets_in(window.resets_at, now)],
                    ))
            }))
    }
}

/// "5 h ▬▬▬── 12% in 3 h 5 min".
fn limit_line(label: &'static str, window: LimitWindow, now: SystemTime, ui: UiColors) -> Div {
    let color = level_color(window.utilization, ui);
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(theme::TEXT_SM))
        .child(
            div()
                .flex_none()
                .w(px(46.))
                .text_color(ui.text_muted)
                .child(label),
        )
        .child(div().flex_1().child(ui::meter(
            window.utilization,
            color.unwrap_or(ui.accent),
            ui,
        )))
        .child(
            div()
                .flex_none()
                .w(px(36.))
                .text_right()
                .text_color(color.unwrap_or(ui.foreground))
                .child(format!("{}%", agents::percent(window.utilization))),
        )
        .child(
            div()
                .flex_none()
                .w(px(110.))
                .truncate()
                .text_right()
                .text_color(ui.text_muted)
                .child(agents::resets_in(window.resets_at, now)),
        )
}

impl Render for LimitsPopover {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let now = SystemTime::now();
        let agents = limited(cx);
        let refreshing = agents
            .iter()
            .any(|(agent, _)| self.store.read(cx).is_refreshing_limits(agent.id.as_str()));
        let rows: Vec<Div> = agents
            .iter()
            .enumerate()
            .map(|(index, (agent, limits))| {
                Self::render_agent(agent, limits.as_ref(), now, ui).when(index > 0, |row| {
                    row.border_t_1().border_color(ui.island_border)
                })
            })
            .collect();
        ui::popover(ui)
            .track_focus(&self.focus_handle)
            .w(px(WIDTH))
            .px(px(10.))
            .py_2()
            .text_size(px(theme::TEXT_MD))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => cx.emit(DismissEvent),
                    "enter" => this.refresh(cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(
                div().h(px(28.)).pl_1().flex().items_center().child(
                    div()
                        .flex_1()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Subscription Limits")),
                ),
            )
            .when(rows.is_empty(), |body| {
                body.child(
                    div()
                        .px_1()
                        .py_2()
                        .text_color(ui.text_muted)
                        .child(tr("No agent that is turned on has limits")),
                )
            })
            .when(!rows.is_empty(), |body| {
                body.children(rows).child(ui::divider(ui).my_1()).child(
                    div()
                        .id("limits-refresh")
                        .h(px(30.))
                        .px_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(RADIUS_SM))
                        .when(refreshing, |button| button.opacity(BUSY_OPACITY))
                        .when(!refreshing, |button| {
                            button
                                .cursor_pointer()
                                .hover(move |style| style.bg(ui.hover))
                                .on_click(cx.listener(|this, _, _, cx| this.refresh(cx)))
                        })
                        .child(icon(IconName::Refresh, ui.text_muted).size(px(15.)))
                        .child(if refreshing {
                            tr("Refreshing…")
                        } else {
                            tr("Refresh")
                        }),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_agent_waits_for_the_later_of_the_windows_used_up() {
        let window = |utilization, hours: u64| {
            Some(LimitWindow {
                utilization,
                resets_at: SystemTime::UNIX_EPOCH + Duration::from_secs(hours * 3600),
            })
        };
        assert!(exhausted([window(0.99, 5), window(0.2, 90)]).is_none());
        assert_eq!(exhausted([window(1., 5), window(0.2, 90)]), window(1., 5));
        assert_eq!(
            exhausted([window(1., 5), window(1.02, 90)]),
            window(1.02, 90)
        );
    }
}
