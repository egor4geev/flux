use flux_flow::{DigestEntry, FlowId, PauseReason, QueuedEvent};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, px};

use crate::model::summary::now_unix;
use crate::service::digest_reason_label;
use crate::summary::pause_reason_until;
use crate::ui::editor::FlowsView;
use crate::ui::overlays::implementations::panels::{list_note, list_section};
use crate::ui::overlays::relative_time_label;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::theme::UiColors;

/// The country check and a missing agent aren't soft limits: running now would only put the
/// event back.
fn can_run_now(reason: &PauseReason) -> bool {
    !matches!(
        reason,
        PauseReason::RegionBlocked { .. } | PauseReason::RegionChecking | PauseReason::NoReadyAgent
    )
}

impl FlowsView {
    /// The events on pause, and the ones that came while Flux was closed.
    pub(super) fn render_queue(&self, ui: UiColors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(model) = self.model(cx) else {
            return Vec::new();
        };
        let (queue, digest, stopped) = {
            let state = model.read(cx).snapshot();
            (
                state.paused_queue.clone(),
                state.digest.clone(),
                state.kill_switch,
            )
        };
        if queue.is_empty() && digest.is_empty() {
            return vec![
                list_note(
                    tr("Nothing is paused or waiting in the offline digest."),
                    ui,
                )
                .into_any_element(),
            ];
        }
        let mut rows = Vec::with_capacity(queue.len() + digest.len() + 2);
        if !queue.is_empty() {
            rows.push(
                list_section(tr("Paused queue"), ui)
                    .pt(px(4.))
                    .into_any_element(),
            );
            rows.extend(
                queue
                    .iter()
                    .map(|item| self.queued_row(item, stopped, ui, cx)),
            );
        }
        if !digest.is_empty() {
            rows.push(list_section(tr("While Flux was closed"), ui).into_any_element());
            rows.extend(
                digest
                    .iter()
                    .map(|item| self.digest_row(item, stopped, ui, cx)),
            );
        }
        rows
    }

    fn flow_name(&self, id: &FlowId, cx: &gpui::App) -> String {
        self.model(cx)
            .and_then(|model| {
                let flows = &model.read(cx).snapshot().flows;
                flows
                    .iter()
                    .find(|flow| &flow.id == id)
                    .map(|flow| flow.name.clone())
            })
            .unwrap_or_else(|| id.0.clone())
    }

    fn queued_row(
        &self,
        item: &QueuedEvent,
        stopped: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let age = relative_time_label(now_unix().saturating_sub(item.first_queued_at_unix));
        let about = [
            self.flow_name(&item.flow_id, cx),
            pause_reason_until(&item.reason),
            age,
        ];
        let title = counted(&item.latest_event.label, item.coalesced_count);
        let (flow_id, key) = (item.flow_id.clone(), item.coalesce_key.clone());
        let id = SharedString::from(format!("run-queued-{}-{}", flow_id.0, key));
        queue_row(title, about.join(" · "), ui)
            .when(!stopped && can_run_now(&item.reason), |row| {
                row.child(
                    ui::text_button(id, tr("Run now"), false, ui)
                        .flex_none()
                        .tooltip(ui::tooltip(
                            tr("Run without waiting: quiet hours, the pause \
                                between replies and the quota reserve don't \
                                hold this run"),
                            None,
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(model) = this.model(cx) {
                                model.update(cx, |model, cx| {
                                    model.run_queued_now(flow_id.clone(), key.clone(), cx);
                                });
                            }
                        })),
                )
            })
            .into_any_element()
    }

    fn digest_row(
        &self,
        item: &DigestEntry,
        stopped: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let about = [
            self.flow_name(&item.flow_id, cx),
            digest_reason_label(&item.reason).to_string(),
            relative_time_label(now_unix().saturating_sub(item.added_at_unix)),
        ];
        let id = &item.digest_id;
        let (process_id, hide_id) = (id.clone(), id.clone());
        queue_row(
            counted(&item.event.label, item.coalesced_count),
            about.join(" · "),
            ui,
        )
        .child(
            ui::available(
                ui::text_button(
                    SharedString::from(format!("process-digest-{id}")),
                    tr("Process"),
                    false,
                    ui,
                )
                .flex_none(),
                !stopped,
            )
            .when(!stopped, |button| {
                button.on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(model) = this.model(cx) {
                        model.update(cx, |model, cx| model.process_digest(process_id.clone(), cx));
                    }
                }))
            }),
        )
        .child(
            ui::icon_button(
                SharedString::from(format!("dismiss-digest-{id}")),
                IconName::Close,
                ui,
            )
            .flex_none()
            .tooltip(ui::tooltip(tr("Hide"), None))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(model) = this.model(cx) {
                    model.update(cx, |model, cx| model.dismiss_digest(hide_id.clone(), cx));
                }
            })),
        )
        .into_any_element()
    }
}

/// «Deploy failed ×3»: the events that came one after another are one row.
fn counted(label: &str, count: u32) -> String {
    if count > 1 {
        format!("{label} ×{count}")
    } else {
        label.to_string()
    }
}

fn queue_row(title: String, about: String, ui: UiColors) -> Div {
    div()
        .min_h(px(46.))
        .pl(px(9.))
        .pr(px(5.))
        .py(px(4.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(ui::RADIUS_SM))
        .hover(move |style| style.bg(ui.hover))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(11.5))
                        .text_color(ui.text_muted)
                        .child(about),
                ),
        )
}
