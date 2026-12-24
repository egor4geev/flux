use std::time::SystemTime;

use flux_agent::{AgentDescriptor, RateLimits};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::{tr, trf};
use flux_base::theme::{self, Theme, UiColors};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, SharedString, div, px};

use crate::model::console::{resets_at, seconds, shown_window};
use crate::ui::console::AgentConsole;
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
            rows.extend(self.render_agent_limit_row(desc, &limits, refreshing, now, ui, cx));
        }
        if rows.is_empty() {
            return None;
        }
        Some(
            div()
                .flex_none()
                .border_t_1()
                .border_color(ui.divider)
                .px(px(10.))
                .py(px(8.))
                .flex()
                .flex_col()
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
    ) -> Option<AnyElement> {
        let id = desc.id.as_str();
        let (window, is_week) = shown_window(limits)?;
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
        let color = match agents::limit_level(window.utilization) {
            agents::LimitLevel::Normal => ui.accent,
            agents::LimitLevel::Warning => ui.warning,
            agents::LimitLevel::Critical => ui.error,
        };
        let percent = agents::percent(window.utilization);
        let row = div()
            .id(SharedString::from(format!("agents-limits-{id}")))
            .h(px(ui::metrics(cx).row - 3.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_soft)
            .hover(move |style| style.bg(ui.hover))
            .when(refreshing, |row| row.opacity(0.6))
            .tooltip(ui::tooltip(tip, None))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.store
                    .update(cx, |store, cx| store.refresh_limits_now(&click_id, cx));
            }))
            .child(flux_base::icons::agent_brand_icon(desc, 14., ui))
            .child(div().flex_1().min_w_0().truncate().child(desc.name.clone()))
            // The week shows only when it is what runs out: it says so.
            .when(is_week, |row| {
                row.child(div().flex_none().text_color(color).child(tr("7d")))
            })
            .child(div().flex_none().flex().w(px(80.)).child(ui::meter(
                window.utilization,
                color,
                ui,
            )))
            .child(
                div()
                    .flex_none()
                    .w(px(34.))
                    .text_right()
                    .text_size(px(theme::TEXT_XS))
                    .child(format!("{percent}%")),
            );
        Some(row.into_any_element())
    }
}
