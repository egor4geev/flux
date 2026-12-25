use std::time::SystemTime;

use flux_agent::AgentDescriptor;
use flux_flow::Flow;
use gpui::prelude::*;
use gpui::{App, Div, Stateful, div, px, relative};

use crate::ui::editor::FlowsView;
use crate::ui::overlays::implementations::panels::list_section;
use crate::ui::overlays::selected_flow_reserves;
use flux_agents::{self as agents, LimitLevel};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::theme::{self, UiColors};

impl FlowsView {
    /// The agents' five-hour limits, with the mark where the open flow stops using each.
    pub(super) fn render_agent_limits(&self, flow: Option<&Flow>, ui: UiColors, cx: &App) -> Div {
        let factories = flux_base::agent_registry::enabled_factories(cx);
        let reserves = selected_flow_reserves(flow);
        div()
            .flex_none()
            .px(px(12.))
            .pb(px(11.))
            .border_t_1()
            .border_color(ui.divider)
            .child(
                list_section(tr("Agent limits (5 h)"), ui)
                    .px_0()
                    .pt(px(9.))
                    .pb(px(4.)),
            )
            .when(factories.is_empty(), |list| {
                list.child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.text_muted)
                        .child(tr("No agents enabled in Settings.")),
                )
            })
            .children(factories.into_iter().map(|factory| {
                let about = factory.descriptor();
                let reserve = reserves.get(about.id.as_str()).copied().unwrap_or(20);
                limit_row(about, 100u8.saturating_sub(reserve), ui, cx)
            }))
    }
}

/// An agent's row: how much of its limit is used and the `cap` flows stop at.
fn limit_row(about: &AgentDescriptor, cap: u8, ui: UiColors, cx: &App) -> Stateful<Div> {
    let limit =
        agents::limits_for(about.id.as_str(), cx).and_then(|limits| limits.five_hour.as_ref());
    let used = limit.map(|limit| agents::percent(limit.utilization));
    let level = limit.map(|limit| agents::limit_level(limit.utilization));
    let fill = match level {
        Some(LimitLevel::Critical) => ui.error,
        Some(LimitLevel::Warning) => ui.warning,
        _ => ui.accent,
    };
    let numbers = match used {
        Some(used) => format!("{used} / {cap} %"),
        None => tr("No data yet").to_string(),
    };
    let reset = limit
        .map(|limit| agents::resets_in(limit.resets_at, SystemTime::now()))
        .filter(|reset| !reset.is_empty());
    let mut hint = trf("Flows stop at {0} %", &[&cap.to_string()]);
    if let Some(reset) = reset {
        hint = format!("{hint} · {}", trf("resets {0}", &[&reset]));
    }
    div()
        .id(gpui::SharedString::from(format!(
            "flows-limit-{}",
            about.id.as_str()
        )))
        .h(px(21.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(11.5))
        .tooltip(ui::tooltip(hint, None))
        .child(
            div()
                .flex_none()
                .w(px(52.))
                .truncate()
                .text_color(ui.text_soft)
                .child(about.name.clone()),
        )
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .child(ui::meter(used.unwrap_or(0) as f32 / 100., fill, ui).min_w_0())
                .child(
                    div()
                        .absolute()
                        .top(px(-2.))
                        .bottom(px(-2.))
                        .left(relative(f32::from(cap) / 100.))
                        .w(px(2.))
                        .rounded(px(1.))
                        .bg(ui.amber),
                ),
        )
        .child(
            div()
                .flex_none()
                .text_color(if level == Some(LimitLevel::Critical) {
                    ui.error
                } else {
                    ui.text_muted
                })
                .child(numbers),
        )
}
