use std::time::SystemTime;

use flux_agent::{AgentDescriptor, LimitWindow, RateLimits};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::motion::{self, TransitionExt};
use flux_base::theme::{self, Theme, UiColors};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Hsla, SharedString, div, px};

use crate::model::console::{resets_at, seconds};
use crate::ui::console::AgentConsole;
use crate::ui::console::implementations::agent_console::{ROW_INSET, ROW_PADDING};
use crate::{self as agents};

impl AgentConsole {
    pub(in crate::ui::console) fn render_limits(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ui = Theme::ui(cx);
        let now = SystemTime::now();
        let mut rows: Vec<AnyElement> = Vec::new();
        for factory in flux_base::agent_registry::enabled_factories(cx) {
            let desc = factory.descriptor();
            let id = desc.id.as_str();
            if id == "claude" && !flux_base::settings::claude(cx).show_limits {
                continue;
            }
            if !factory.capabilities().rate_limits {
                continue;
            }
            let Some(limits) = agents::limits_for(id, cx).cloned() else {
                continue;
            };
            let refreshing = self.store.read(cx).is_refreshing_limits(id);
            rows.push(self.render_agent_limit_row(desc, &limits, refreshing, now, ui, cx));
        }
        if rows.is_empty() {
            return None;
        }
        Some(
            div()
                .flex_none()
                .border_t_1()
                .border_color(ui.island_border)
                .px(px(ROW_INSET + ROW_PADDING - 2.))
                .py(px(10.))
                .flex()
                .flex_col()
                .gap(px(5.))
                .children(rows)
                .into_any_element(),
        )
    }

    fn render_agent_limit_row(
        &self,
        desc: &AgentDescriptor,
        limits: &RateLimits,
        refreshing: bool,
        now: SystemTime,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = desc.id.as_str();
        let brand = flux_base::icons::agent_brand_color(desc, ui);
        let mut tip_parts: Vec<String> = Vec::new();
        if let Some(w) = limits.five_hour {
            tip_parts.push(trf(
                "5 h: {0}% ({1})",
                &[
                    &agents::percent(w.utilization),
                    &resets_at(seconds(now), seconds(w.resets_at)),
                ],
            ));
        }
        if let Some(w) = limits.seven_day {
            tip_parts.push(trf(
                "7 days: {0}% ({1})",
                &[
                    &agents::percent(w.utilization),
                    &resets_at(seconds(now), seconds(w.resets_at)),
                ],
            ));
        }
        let action_hint = if refreshing {
            tr("Refreshing…")
        } else {
            tr("Click to refresh")
        };
        let tip = format!("{} — {}\n{}", desc.name, tip_parts.join(" · "), action_hint);
        let click_id = id.to_string();
        div()
            .id(SharedString::from(format!("agents-limits-{id}")))
            .flex()
            .items_center()
            .gap_2()
            .px_1()
            .mx(px(-4.))
            .py(px(2.))
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .when(refreshing, |row| row.opacity(0.6))
            .tooltip(ui::tooltip(tip, None))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.store
                    .update(cx, |store, cx| store.refresh_limits_now(&click_id, cx));
            }))
            .child(
                div()
                    .flex_none()
                    .w(px(74.))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(flux_base::icons::agent_brand_icon(desc, 12., ui))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::TEXT_XS + 0.5))
                            .text_color(ui.foreground)
                            .child(desc.name.clone()),
                    ),
            )
            .children(
                limits
                    .five_hour
                    .map(|w| limit_bar_cell(format!("limit-{id}-5h"), tr("5h"), w, brand, ui)),
            )
            .children(
                limits
                    .seven_day
                    .map(|w| limit_bar_cell(format!("limit-{id}-7d"), tr("7d"), w, brand, ui)),
            )
            .into_any_element()
    }
}

fn limit_bar_cell(
    key: String,
    label: &'static str,
    window: LimitWindow,
    brand: Hsla,
    ui: UiColors,
) -> impl IntoElement {
    let color = match agents::limit_level(window.utilization) {
        agents::LimitLevel::Normal => brand,
        agents::LimitLevel::Warning => ui.warning,
        agents::LimitLevel::Critical => ui.error,
    };
    let share = window.utilization.clamp(0., 1.);
    let pct = format!("{}%", agents::percent(window.utilization));
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap_1p5()
        .child(
            div()
                .flex_none()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.dim)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .h(px(3.))
                .rounded(px(2.))
                .bg(UiColors::tint(ui.foreground, 0.08))
                .child(div().h_full().rounded(px(2.)).bg(color).with_transition(
                    SharedString::from(key),
                    share,
                    motion::SMOOTH,
                    |fill, share| fill.w(gpui::relative(share)),
                )),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(pct),
        )
}
