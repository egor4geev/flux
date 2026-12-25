use flux_base::components::{self as ui, NoticeKind};
use gpui::prelude::*;
use gpui::{Context, Div, div};
use serde_json::Value;

use crate::templates::trigger_choices_for_plugin;
use crate::ui::editor::{FlowsView, PausePolicyChoice, trigger_label};
use crate::ui::inspector::{
    insp_field, insp_hint, insp_options, insp_pair, insp_param, insp_section, insp_toggle,
};
use crate::view::catalog::plugin_trigger_choices;
use flux_base::i18n::tr;
use flux_base::theme::UiColors;

/// The intervals offered by a click, in minutes.
const INTERVALS: [(&str, &str); 5] = [
    ("15", "15 min"),
    ("30", "30 min"),
    ("60", "1 hour"),
    ("240", "4 hours"),
    ("1440", "24 hours"),
];
/// The cron expressions offered by a click.
const CRONS: [(&str, &str); 4] = [
    ("0 * * * *", "Every hour"),
    ("*/30 * * * *", "Every 30 min"),
    ("0 9 * * 1-5", "Weekdays 09:00"),
    ("0 18 * * *", "Daily 18:00"),
];

impl FlowsView {
    pub(super) fn render_trigger_inspector(
        &self,
        cfg: &flux_flow::TriggerConfig,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        if cfg.plugin_id == flux_flow::TIMER_PLUGIN_ID {
            return div()
                .child(self.timer_section(ui, cx))
                .child(self.pause_section(
                    [
                        PausePolicyChoice::DropWhilePaused,
                        PausePolicyChoice::QueueAndRun,
                    ],
                    ui,
                    cx,
                ));
        }
        div()
            .child(self.trigger_event_section(&cfg.plugin_id, ui, cx))
            .child(
                self.pause_section(
                    [
                        PausePolicyChoice::QueueAndRun,
                        PausePolicyChoice::WaitUntilStale,
                        PausePolicyChoice::DropWhilePaused,
                    ],
                    ui,
                    cx,
                )
                .child(insp_pair(
                    insp_field(
                        tr("Stale cutoff (min)"),
                        self.trigger_stale_mins_input.clone(),
                        ui,
                    ),
                    insp_field(tr("Coalesce key"), self.trigger_coalesce_input.clone(), ui),
                )),
            )
            .child(self.trigger_params_section(ui, cx))
    }

    /// Which of the plugin's events starts the flow.
    fn trigger_event_section(&self, plugin: &str, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let declared = plugin_trigger_choices(plugin, cx);
        // The plugin isn't here to tell its events: the known ones.
        let known = declared.is_empty();
        let events: Vec<(String, String)> = if known {
            trigger_choices_for_plugin(plugin)
                .iter()
                .map(|&(id, _)| (id.to_string(), trigger_label(id).to_string()))
                .collect()
        } else {
            declared
                .into_iter()
                .map(|choice| (choice.id, choice.title))
                .collect()
        };
        let items: Vec<(String, String, bool)> = events
            .into_iter()
            .map(|(id, title)| {
                let active = self.form_trigger_id == id;
                (id, title, active)
            })
            .collect();
        insp_section(tr("Event"), ui)
            .child(insp_options(
                "insp-trigger",
                None,
                items,
                ui,
                cx,
                move |this, id, cx| {
                    this.form_trigger_id = id.clone();
                    if !known {
                        this.reload_trigger_schema_params(cx);
                    }
                },
            ))
            .child(insp_toggle(
                "insp-filter-self",
                tr("Ignore own messages (anti-loop)"),
                None,
                self.form_filter_self,
                ui,
                cx,
                |this, on| this.form_filter_self = on,
            ))
    }

    fn pause_section<const N: usize>(
        &self,
        choices: [PausePolicyChoice; N],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let items = choices.map(|choice| {
            (
                choice,
                choice.label().to_string(),
                self.form_pause_policy == choice,
            )
        });
        insp_section(tr("When paused"), ui)
            .child(insp_options(
                "insp-pause-policy",
                None,
                items,
                ui,
                cx,
                |this, choice, _| {
                    this.form_pause_policy = *choice;
                },
            ))
            .child(insp_hint(
                tr("When paused (limits, country, or quiet hours)"),
                ui,
            ))
    }

    fn trigger_params_section(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let section = insp_section(tr("Trigger parameters"), ui);
        if !self.trigger_params.is_empty() {
            let view = cx.entity().downgrade();
            return section.children(self.trigger_params.iter().enumerate().map(
                |(index, param)| {
                    insp_param(
                        ("trig-param", index),
                        param,
                        ui,
                        view.clone(),
                        |this, index| {
                            this.trigger_last_focused_param = Some(index);
                        },
                    )
                },
            ));
        }
        let text = self.trigger_settings_json_input.read(cx).text();
        let invalid =
            !text.trim().is_empty() && serde_json::from_str::<Value>(text.trim()).is_err();
        section
            .child(insp_field(
                tr("Settings JSON (optional)"),
                self.trigger_settings_json_input.clone(),
                ui,
            ))
            .when(invalid, |section| {
                section.child(ui::notice(
                    NoticeKind::Error,
                    tr("Invalid JSON — keeping previous settings until fixed"),
                    ui,
                ))
            })
    }

    fn timer_section(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let is_cron = self.form_trigger_id == flux_flow::TIMER_CRON_TRIGGER;
        let input = if is_cron {
            &self.timer_cron_input
        } else {
            &self.timer_interval_input
        };
        let text = input.read(cx).text().trim().to_string();
        let settings = if is_cron {
            serde_json::json!({ "cron": text })
        } else {
            serde_json::json!({ "interval_mins": text.parse::<u64>().unwrap_or(0) })
        };
        let error = flux_flow::validate_timer_settings(&self.form_trigger_id, &settings).err();
        let presets: &'static [(&str, &str)] = if is_cron { &CRONS } else { &INTERVALS };
        let kinds = [
            (
                flux_flow::TIMER_INTERVAL_TRIGGER,
                tr("Interval").to_string(),
                !is_cron,
            ),
            (
                flux_flow::TIMER_CRON_TRIGGER,
                tr("Cron").to_string(),
                is_cron,
            ),
        ];
        insp_section(tr("Schedule"), ui)
            .child(insp_options(
                "insp-timer-kind",
                None,
                kinds,
                ui,
                cx,
                |this, kind, _| {
                    this.form_trigger_id = kind.to_string();
                },
            ))
            .child(insp_field(
                if is_cron {
                    tr("Cron expression (min hour day month weekday)")
                } else {
                    tr("Every (minutes)")
                },
                input.clone(),
                ui,
            ))
            .child(insp_options(
                "insp-timer-preset",
                None,
                presets
                    .iter()
                    .map(|&(value, name)| (value, tr(name).to_string(), text == value)),
                ui,
                cx,
                move |this, value, cx| {
                    let input = if is_cron {
                        &this.timer_cron_input
                    } else {
                        &this.timer_interval_input
                    };
                    input
                        .clone()
                        .update(cx, |input, cx| input.set_text(value, cx));
                },
            ))
            .when(is_cron, |section| {
                section.child(insp_hint(
                    tr("Uses local system time. Weekday: 0 or 7 = Sun, 1–5 = Mon–Fri."),
                    ui,
                ))
            })
            .children(error.map(|error| ui::notice(NoticeKind::Error, error, ui)))
    }
}
