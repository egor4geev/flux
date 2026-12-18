//! Right floating/docked Inspector for Automations (ADR-045, Part 3a).
//!
//! Displays either:
//! - Selected node inspector with two tabs: **Settings** (per-node parameters, clickable
//!   `{{variable}}` insertion chips, and the "With approval ↔ Full autonomy" trust toggle gated by
//!   the safety confirmation dialog) and **Data** (real in-memory Input/Output JSON from the
//!   highlighted run or last Dry Run).
//! - Flow settings panel (flow name, scope, inline Dry Run sample input + report, Delete flow).

use flux_agent::{EffortOption, ModelOption};
use flux_flow::{
    AgentSelection, ApprovalMode, DryRunReport, Flow, FlowScope, Node, NodeKind, RunStatus,
    SandboxProfile, StepIoRecord,
};
use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, FontWeight, IntoElement, SharedString, div,
    prelude::*, px,
};
use serde_json::Value;

use super::canvas::{node_accent_color, node_icon_name, node_source_label};
use super::editor::{
    ConditionCombinator, ConditionOpChoice, FlowsView, InspectorTab, OverlayMetrics,
    PausePolicyChoice, ResolvedTrace, format_duration_ms, has_invalid_quiet_hours,
    plugin_short_name, port_label, port_label_for_node, run_status_label, trigger_label,
};
use super::overlays::overlay_panel;
use crate::base::components::{self as ui, RADIUS_MD, RADIUS_SM, RADIUS_XS};
use crate::base::icons::{IconName, icon};
use crate::base::input::TextInput;
use crate::base::settings::UiStyle;
use crate::base::theme::{self, UiColors};
use crate::base::{agent_registry, motion};
use crate::flows::models::{MODEL_FAST, MODEL_STRONG, router_upstream};
use crate::flows::templates::trigger_choices_for_plugin;
use crate::flows::view::catalog::{self, plugin_trigger_choices};
use crate::flows::{service::pause_reason_label, summary::localized_run_summary};
use crate::i18n::{tr, trf};

impl FlowsView {
    /// Renders the right slide-in Inspector when open or sliding out.
    pub(super) fn render_inspector(
        &self,
        flow: Option<&Flow>,
        trace: Option<&ResolvedTrace>,
        metrics: OverlayMetrics,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let inspector_t = metrics.inspector_t;
        if inspector_t <= 0.001 {
            return None;
        }
        let flow = flow?;
        let flat = style == UiStyle::Flat;
        let top = if flat { 0.0 } else { metrics.margin + 46.0 };
        let right = if flat { 0.0 } else { metrics.margin };
        let bottom_closed = if flat { 0.0 } else { metrics.margin };
        let bottom_open = if flat {
            metrics.pulse_h
        } else {
            metrics.margin + metrics.pulse_h + 10.0
        };
        let bottom = motion::lerp(bottom_closed, bottom_open, metrics.pulse_t);
        let slide_x = (metrics.inspector_w + right + 12.0) * (1.0 - inspector_t);

        let inspected_id = if self.inspector_open {
            self.selected_node.as_ref()
        } else {
            self.selected_node
                .as_ref()
                .or(self.leaving_inspector_node.as_ref())
        };
        let selected_node = inspected_id.and_then(|nid| flow.node(nid));

        let panel = overlay_panel(style, ui)
            .absolute()
            .top(px(top))
            .right(px(right - slide_x))
            .bottom(px(bottom))
            .w(px(metrics.inspector_w))
            .opacity(inspector_t.clamp(0.0, 1.0))
            .when(flat, |d| d.border_l_1().border_color(ui.island_border))
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(self.render_inspector_header(flow, selected_node, ui, cx))
            .when(selected_node.is_some(), |p| {
                p.child(self.render_inspector_tabs(ui, cx))
            })
            .child(
                div()
                    .id("flows-inspector-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .map(|body| match selected_node {
                        _ if self.multi_selection.len() >= 2 => {
                            self.render_multi_select_body(body, ui, cx)
                        }
                        Some(node) => match self.inspector_tab {
                            InspectorTab::Settings => {
                                self.render_node_settings_tab(body, flow, node, ui, cx)
                            }
                            InspectorTab::Data => {
                                self.render_node_data_tab(body, flow, node, trace, ui, cx)
                            }
                        },
                        None => self.render_flow_settings_body(body, flow, ui, cx),
                    }),
            );

        if !self.inspector_open {
            Some(motion::inert(panel).into_any_element())
        } else {
            Some(panel.into_any_element())
        }
    }

    fn render_inspector_header(
        &self,
        flow: &Flow,
        node: Option<&Node>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (glyph, tint, title) = match node {
            Some(node) => (
                node_icon_name(&node.kind),
                node_accent_color(&node.kind, ui),
                node.title.clone(),
            ),
            None => (IconName::Flows, ui.accent_text, flow.name.clone()),
        };

        div()
            .flex_none()
            .h(px(40.))
            .px_3()
            .border_b_1()
            .border_color(ui.divider)
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .size(px(24.))
                    .rounded(px(7.))
                    .bg(UiColors::tint(tint, 0.16))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(glyph, tint).size(px(14.))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .child(title),
            )
            .when(self.dirty, |hd| {
                hd.child(
                    ui::primary_button("inspector-save-flow", tr("Save"), true, ui).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.save_current(false, cx);
                        }),
                    ),
                )
            })
            .child(
                ui::icon_button("close-inspector", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close inspector"), None))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_inspector_commit(cx);
                    })),
            )
    }

    fn render_inspector_tabs(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_none()
            .px_2p5()
            .py_1p5()
            .border_b_1()
            .border_color(ui.divider)
            .bg(ui.input_background)
            .flex()
            .items_center()
            .gap_1()
            .child(self.inspector_tab_btn(
                "insp-tab-settings",
                InspectorTab::Settings,
                tr("Settings"),
                ui,
                cx,
            ))
            .child(self.inspector_tab_btn("insp-tab-data", InspectorTab::Data, tr("Data"), ui, cx))
    }

    fn inspector_tab_btn(
        &self,
        id: &'static str,
        tab: InspectorTab,
        label: &'static str,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.inspector_tab == tab;
        div()
            .id(id)
            .flex_1()
            .h(px(24.))
            .rounded(px(RADIUS_SM))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_size(px(theme::TEXT_XS))
            .when(active, |d| {
                d.bg(ui.list_selected_inactive)
                    .text_color(ui.foreground)
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(!active, |d| {
                d.text_color(ui.text_muted)
                    .font_weight(FontWeight::MEDIUM)
                    .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
            })
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.inspector_tab != tab {
                    this.inspector_tab = tab;
                    cx.notify();
                }
            }))
    }

    // --- Node Settings Tab ---

    fn render_node_settings_tab(
        &self,
        body: gpui::Stateful<gpui::Div>,
        flow: &Flow,
        node: &Node,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let autonomy_valid = flow.is_full_autonomy_valid();
        let body = body.child(
            insp_section(ui)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ui.foreground)
                                .child(tr("Block title")),
                        )
                        .child(ui::badge(node_source_label(&node.kind, cx), ui.text_muted)),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .child(self.node_title_input.clone()),
                )
                .when(!node.description.is_empty(), |sec| {
                    sec.child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(node.description.clone()),
                    )
                }),
        );

        let body = match &node.kind {
            NodeKind::Trigger(cfg) => body
                .children(self.render_trigger_target_section(flow, &cfg.plugin_id, ui, cx))
                .child(self.render_trigger_inspector(cfg, ui, cx)),
            NodeKind::Guard(_) => body.child(self.render_guard_inspector(flow, ui, cx)),
            NodeKind::QuotaRouter(_) => {
                body.child(self.render_quota_inspector(flow.private, ui, cx))
            }
            NodeKind::Agent(_) => body.child(self.render_agent_inspector(flow, ui, cx)),
            NodeKind::Approval(_) => body
                .child(self.render_approval_trust_section(flow.private, autonomy_valid, ui, cx))
                .child(self.render_approval_fields_section(flow, ui, cx)),
            NodeKind::PluginAction(cfg) => body
                .when(cfg.write, |b| {
                    b.child(self.render_approval_trust_section(
                        flow.private,
                        autonomy_valid,
                        ui,
                        cx,
                    ))
                })
                .children(self.render_action_target_section(flow, cfg, ui, cx))
                .child(self.render_plugin_action_inspector(flow, cfg, ui, cx)),
            NodeKind::FluxOp(op) => body.child(self.render_flux_op_inspector(flow, op, ui, cx)),
        };

        // Footer actions for every block: Duplicate & Delete (both undoable via ⌘Z).
        let dup_id = node.id.clone();
        let del_id = node.id.clone();
        body.child(
            div()
                .p_3()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id("insp-duplicate-node")
                        .flex_1()
                        .h(px(28.))
                        .px_2p5()
                        .rounded(px(RADIUS_SM))
                        .border_1()
                        .border_color(ui.input_border)
                        .bg(ui.input_background)
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .text_size(px(theme::TEXT_XS))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ui.foreground)
                        .cursor_pointer()
                        .hover(move |s| s.bg(ui.hover))
                        .child(icon(IconName::Copy, ui.text_muted).size(px(12.)))
                        .child(tr("Duplicate"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.duplicate_node_by_id(dup_id.clone(), cx);
                        })),
                )
                .child(
                    div()
                        .id("insp-delete-node")
                        .h(px(28.))
                        .px_2p5()
                        .rounded(px(RADIUS_SM))
                        .border_1()
                        .border_color(UiColors::tint(ui.error, 0.42))
                        .bg(UiColors::tint(ui.error, 0.12))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .text_size(px(theme::TEXT_XS))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ui.error)
                        .cursor_pointer()
                        .hover(move |s| s.bg(UiColors::tint(ui.error, 0.22)))
                        .child(icon(IconName::Trash, ui.error).size(px(12.)))
                        .child(tr("Delete"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.delete_node_by_id(del_id.clone(), cx);
                        })),
                ),
        )
    }

    fn render_trigger_inspector(
        &self,
        cfg: &flux_flow::TriggerConfig,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if cfg.plugin_id == flux_flow::TIMER_PLUGIN_ID {
            return self
                .render_timer_trigger_inspector(ui, cx)
                .into_any_element();
        }
        let plugin_choices = plugin_trigger_choices(&cfg.plugin_id, cx);
        let fallback_choices = trigger_choices_for_plugin(&cfg.plugin_id);
        let filter_self = self.form_filter_self;
        let settings_text = self.trigger_settings_json_input.read(cx).text();
        let settings_invalid = !settings_text.trim().is_empty()
            && serde_json::from_str::<Value>(settings_text.trim()).is_err();

        div()
            .flex()
            .flex_col()
            .child(
                insp_section(ui)
                    .child(ui::section_label(tr("Trigger"), ui))
                    .when(!plugin_choices.is_empty(), |sec| {
                        sec.child(div().flex().flex_wrap().gap_1p5().children(
                            plugin_choices.iter().enumerate().map(|(idx, choice)| {
                                let id = choice.id.clone();
                                let active = self.form_trigger_id == id;
                                chip_button(("insp-trigger", idx), choice.title.clone(), active, ui)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.form_trigger_id = id.clone();
                                        this.reload_trigger_schema_params(cx);
                                        this.on_form_edited(cx);
                                    }))
                            }),
                        ))
                    })
                    .when(
                        plugin_choices.is_empty() && !fallback_choices.is_empty(),
                        |sec| {
                            sec.child(div().flex().flex_wrap().gap_1p5().children(
                                fallback_choices.iter().enumerate().map(|(idx, &(id, _))| {
                                    let active = self.form_trigger_id == id;
                                    chip_button(
                                        ("insp-trigger-fb", idx),
                                        trigger_label(id),
                                        active,
                                        ui,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.form_trigger_id = id.to_string();
                                            this.on_form_edited(cx);
                                        },
                                    ))
                                }),
                            ))
                        },
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.foreground)
                                    .child(tr("Ignore own messages (anti-loop)")),
                            )
                            .child(div().flex_none().child(
                                ui::switch("insp-filter-self", filter_self, ui).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.form_filter_self = !filter_self;
                                        this.on_form_edited(cx);
                                    }),
                                ),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.text_muted)
                                    .child(tr("When paused (limits, country, or quiet hours)")),
                            )
                            .child(
                                div().flex().flex_wrap().gap_1p5().children(
                                    [
                                        PausePolicyChoice::QueueAndRun,
                                        PausePolicyChoice::WaitUntilStale,
                                        PausePolicyChoice::DropWhilePaused,
                                    ]
                                    .into_iter()
                                    .map(|choice| {
                                        let active = self.form_pause_policy == choice;
                                        chip_button(
                                            ("insp-pause-policy", choice as usize),
                                            choice.label(),
                                            active,
                                            ui,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.form_pause_policy = choice;
                                                this.on_form_edited(cx);
                                            }),
                                        )
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(insp_field(
                                tr("Stale cutoff (min)"),
                                self.trigger_stale_mins_input.clone(),
                                ui,
                            ))
                            .child(insp_field(
                                tr("Coalesce key"),
                                self.trigger_coalesce_input.clone(),
                                ui,
                            )),
                    ),
            )
            .child(
                insp_section(ui)
                    .child(ui::section_label(tr("Trigger parameters"), ui))
                    .when(!self.trigger_params.is_empty(), |sec| {
                        sec.children(self.trigger_params.iter().enumerate().map(|(i, param)| {
                            render_param_field(
                                ("trig-param", i),
                                param,
                                ui,
                                cx.listener(move |this, _, _, cx| {
                                    this.trigger_last_focused_param = Some(i);
                                    cx.notify();
                                }),
                            )
                        }))
                    })
                    .when(self.trigger_params.is_empty(), |sec| {
                        sec.child(insp_field(
                            tr("Settings JSON (optional)"),
                            self.trigger_settings_json_input.clone(),
                            ui,
                        ))
                        .when(settings_invalid, |s| {
                            s.child(
                                div()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.error)
                                    .child(tr(
                                        "Invalid JSON — keeping previous settings until fixed",
                                    )),
                            )
                        })
                    }),
            )
            .into_any_element()
    }

    fn render_timer_trigger_inspector(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_cron = self.form_trigger_id == flux_flow::TIMER_CRON_TRIGGER;
        let interval_text = self.timer_interval_input.read(cx).text();
        let cron_text = self.timer_cron_input.read(cx).text();
        let preview_settings = if is_cron {
            serde_json::json!({ "cron": cron_text.trim() })
        } else {
            let parsed = interval_text.trim().parse::<u64>().unwrap_or(0);
            serde_json::json!({ "interval_mins": parsed })
        };
        let validation_err =
            flux_flow::validate_timer_settings(&self.form_trigger_id, &preview_settings).err();

        div().flex().flex_col().child(
            insp_section(ui)
                .child(ui::section_label(tr("Schedule"), ui))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1p5()
                        .child(
                            chip_button("insp-timer-interval", tr("Interval"), !is_cron, ui)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.form_trigger_id =
                                        flux_flow::TIMER_INTERVAL_TRIGGER.to_string();
                                    this.on_form_edited(cx);
                                })),
                        )
                        .child(
                            chip_button("insp-timer-cron", tr("Cron"), is_cron, ui).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.form_trigger_id =
                                        flux_flow::TIMER_CRON_TRIGGER.to_string();
                                    this.on_form_edited(cx);
                                }),
                            ),
                        ),
                )
                .when(!is_cron, |sec| {
                    let cur_mins = interval_text.trim().parse::<u64>().unwrap_or(60);
                    sec.child(insp_field(
                        tr("Every (minutes)"),
                        self.timer_interval_input.clone(),
                        ui,
                    ))
                    .child(
                        div().flex().flex_wrap().gap_1().children(
                            [
                                (15u64, tr("15 min")),
                                (30, tr("30 min")),
                                (60, tr("1 hour")),
                                (240, tr("4 hours")),
                                (1440, tr("24 hours")),
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(i, (val, lbl))| {
                                chip_button(("insp-timer-int-preset", i), lbl, cur_mins == val, ui)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.timer_interval_input.update(cx, |inp, cx| {
                                            inp.set_text(&val.to_string(), cx);
                                        });
                                    }))
                            }),
                        ),
                    )
                })
                .when(is_cron, |sec| {
                    let cur_cron = cron_text.trim().to_string();
                    sec.child(insp_field(
                        tr("Cron expression (min hour day month weekday)"),
                        self.timer_cron_input.clone(),
                        ui,
                    ))
                    .child(
                        div().flex().flex_wrap().gap_1().children(
                            [
                                ("0 * * * *", tr("Every hour")),
                                ("*/30 * * * *", tr("Every 30 min")),
                                ("0 9 * * 1-5", tr("Weekdays 09:00")),
                                ("0 18 * * *", tr("Daily 18:00")),
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(i, (expr, lbl))| {
                                chip_button(
                                    ("insp-timer-cron-preset", i),
                                    lbl,
                                    cur_cron == expr,
                                    ui,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.timer_cron_input.update(cx, |inp, cx| {
                                            inp.set_text(expr, cx);
                                        });
                                    },
                                ))
                            }),
                        ),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(tr(
                                "Uses local system time. Weekday: 0 or 7 = Sun, 1–5 = Mon–Fri.",
                            )),
                    )
                })
                .children(validation_err.map(|err| {
                    div()
                        .p_2()
                        .rounded(px(RADIUS_SM))
                        .bg(UiColors::tint(ui.error, 0.12))
                        .border_1()
                        .border_color(UiColors::tint(ui.error, 0.36))
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.error)
                        .child(err)
                }))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.text_muted)
                                .child(tr("When paused (limits, country, or quiet hours)")),
                        )
                        .child(
                            div().flex().flex_wrap().gap_1p5().children(
                                [
                                    PausePolicyChoice::DropWhilePaused,
                                    PausePolicyChoice::QueueAndRun,
                                ]
                                .into_iter()
                                .map(|choice| {
                                    let active = self.form_pause_policy == choice;
                                    chip_button(
                                        ("insp-timer-pause", choice as usize),
                                        choice.label(),
                                        active,
                                        ui,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.form_pause_policy = choice;
                                            this.on_form_edited(cx);
                                        },
                                    ))
                                }),
                            ),
                        ),
                ),
        )
    }

    fn render_guard_inspector(
        &self,
        flow: &Flow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let field_hints = flow_field_hints(flow);
        let is_preserved = matches!(self.cond_mode, ConditionCombinator::CustomPreserved(_));

        div()
            .flex()
            .flex_col()
            .child(
                insp_section(ui)
                    .child(ui::section_label(tr("Anti-loop & Quiet Hours"), ui))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(insp_field(
                                tr("Cooldown (sec)"),
                                self.cooldown_input.clone(),
                                ui,
                            ))
                            .child(insp_field(
                                tr("Max consecutive replies"),
                                self.streak_input.clone(),
                                ui,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(insp_field(
                                tr("Quiet hours from"),
                                self.quiet_start_input.clone(),
                                ui,
                            ))
                            .child(insp_field(tr("to"), self.quiet_end_input.clone(), ui)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1p5()
                            .child(
                                chip_button("quiet-preset-night", "23:00–09:00", false, ui)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.loading_form = true;
                                        this.quiet_start_input
                                            .update(cx, |i, cx| i.set_text("23:00", cx));
                                        this.quiet_end_input
                                            .update(cx, |i, cx| i.set_text("09:00", cx));
                                        this.loading_form = false;
                                        this.on_form_edited(cx);
                                    })),
                            )
                            .child(
                                chip_button("quiet-preset-clear", tr("Clear"), false, ui).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.loading_form = true;
                                        this.quiet_start_input
                                            .update(cx, |i, cx| i.set_text("", cx));
                                        this.quiet_end_input
                                            .update(cx, |i, cx| i.set_text("", cx));
                                        this.loading_form = false;
                                        this.on_form_edited(cx);
                                    }),
                                ),
                            ),
                    )
                    .when(
                        has_invalid_quiet_hours(
                            &self.quiet_start_input.read(cx).text(),
                            &self.quiet_end_input.read(cx).text(),
                        ),
                        |sec| {
                            sec.child(
                                div()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.warning)
                                    .child(tr(
                                        "Use HH:MM format for both times (e.g. 23:00 and 08:00)",
                                    )),
                            )
                        },
                    )
                    .child(insp_field(
                        tr("Only these chats or tasks (optional)"),
                        self.allow_targets_input.clone(),
                        ui,
                    ))
                    .child(insp_field(
                        tr("Exclude chats or tasks (optional)"),
                        self.deny_targets_input.clone(),
                        ui,
                    )),
            )
            .child(
                insp_section(ui)
                    .child(ui::section_label(tr("Condition"), ui))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1p5()
                            .child(
                                chip_button(
                                    "cond-mode-none",
                                    tr("No condition"),
                                    matches!(self.cond_mode, ConditionCombinator::None),
                                    ui,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_condition_combinator(ConditionCombinator::None, cx);
                                })),
                            )
                            .child(
                                chip_button(
                                    "cond-mode-all",
                                    tr("Match all (AND)"),
                                    matches!(self.cond_mode, ConditionCombinator::All),
                                    ui,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_condition_combinator(ConditionCombinator::All, cx);
                                })),
                            )
                            .child(
                                chip_button(
                                    "cond-mode-any",
                                    tr("Match any (OR)"),
                                    matches!(self.cond_mode, ConditionCombinator::Any),
                                    ui,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_condition_combinator(ConditionCombinator::Any, cx);
                                })),
                            ),
                    )
                    .when(is_preserved, |sec| {
                        sec.child(
                            div()
                                .p_2()
                                .rounded(px(RADIUS_SM))
                                .bg(ui.input_background)
                                .border_1()
                                .border_color(ui.divider)
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.text_muted)
                                .child(tr(
                                    "Custom nested condition preserved. Switch to AND/OR or Off above to replace it.",
                                )),
                        )
                    })
                    .when(
                        matches!(
                            self.cond_mode,
                            ConditionCombinator::All | ConditionCombinator::Any
                        ),
                        |sec| {
                            sec.children(self.cond_rules.iter().enumerate().map(|(idx, rule)| {
                                let show_value = rule.op != ConditionOpChoice::Exists;
                                div()
                                    .p_2()
                                    .rounded(px(RADIUS_SM))
                                    .bg(ui.input_background)
                                    .border_1()
                                    .border_color(ui.divider)
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .child(rule.field_input.clone()),
                                            )
                                            .child(
                                                ui::icon_button(
                                                    ("cond-del-rule", idx),
                                                    IconName::Close,
                                                    ui,
                                                )
                                                .tooltip(ui::tooltip(tr("Remove rule"), None))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.remove_condition_rule(idx, cx);
                                                })),
                                            ),
                                    )
                                    .child(div().flex().flex_wrap().gap_1().children(
                                        ConditionOpChoice::ALL.iter().enumerate().map(
                                            |(oi, &op)| {
                                                chip_button(
                                                    ("cond-op", idx * 10 + oi),
                                                    op.label(),
                                                    rule.op == op,
                                                    ui,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(r) = this.cond_rules.get_mut(idx) {
                                                        r.op = op;
                                                        this.on_form_edited(cx);
                                                    }
                                                }))
                                            },
                                        ),
                                    ))
                                    .when(show_value, |card| {
                                        card.child(
                                            div()
                                                .w_full()
                                                .flex()
                                                .flex_col()
                                                .child(rule.value_input.clone()),
                                        )
                                    })
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_1()
                                    .children(field_hints.iter().enumerate().map(|(i, &path)| {
                                        div()
                                            .id(("cond-field-hint", i))
                                            .px_1p5()
                                            .py(px(2.))
                                            .rounded(px(RADIUS_XS))
                                            .bg(ui.accent_soft)
                                            .border_1()
                                            .border_color(UiColors::tint(ui.accent, 0.28))
                                            .font_family(theme::code_font())
                                            .text_size(px(10.))
                                            .text_color(ui.accent_text)
                                            .cursor_pointer()
                                            .hover(move |s| {
                                                s.bg(ui.accent).text_color(ui.on_accent)
                                            })
                                            .child(path)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(last) = this.cond_rules.last() {
                                                    last.field_input.update(cx, |inp, cx| {
                                                        inp.set_text(path, cx);
                                                    });
                                                }
                                            }))
                                    })),
                            )
                            .when(self.cond_rules.len() < 6, |s| {
                                s.child(div().flex().child(
                                    ui::text_button(
                                        "cond-add-rule",
                                        tr("Add rule"),
                                        false,
                                        ui,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.add_condition_rule(cx);
                                    })),
                                ))
                            })
                        },
                    ),
            )
    }

    fn render_quota_inspector(
        &self,
        private: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let keep_awake = self.form_keep_awake;
        let reserve_val = self
            .reserve_5h_input
            .read(cx)
            .text()
            .trim()
            .parse::<u8>()
            .unwrap_or(25)
            .min(95);
        let cap_pct = 100u8.saturating_sub(reserve_val);

        let missing_agents: Vec<(String, String)> = agent_registry::enabled_factories(cx)
            .into_iter()
            .filter(|f| !private || f.supports_private_sessions())
            .filter_map(|f| {
                let d = f.descriptor();
                let aid = d.id.as_str().to_string();
                if self.form_agents.iter().any(|c| c.agent_id == aid) {
                    None
                } else {
                    Some((aid, d.name.clone()))
                }
            })
            .collect();

        insp_section(ui)
            .child(ui::section_label(tr("Limits and country"), ui))
            .child(insp_field(
                tr("Keep 5h quota reserve (%)"),
                self.reserve_5h_input.clone(),
                ui,
            ))
            .child(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(trf(
                        "Automation stops at {0}% of the 5h window, reserving {1}% for manual work.",
                        &[&cap_pct.to_string(), &reserve_val.to_string()],
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.foreground)
                            .child(tr("Keep computer awake while running")),
                    )
                    .child(
                        div().flex_none().child(
                            ui::switch("insp-keep-awake", keep_awake, ui).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.form_keep_awake = !keep_awake;
                                    this.on_form_edited(cx);
                                },
                            )),
                        ),
                    ),
            )
            .when(!self.form_agents.is_empty(), |sec| {
                sec.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.text_muted)
                                .child(tr("Agent priority order")),
                        )
                        .children(self.form_agents.iter().enumerate().map(|(index, cand)| {
                            let factory = crate::base::agent_registry::factory(&cand.agent_id, cx);
                            let unavailable = private && factory.as_ref().is_some_and(|f| !f.supports_private_sessions());
                            let label = factory.map(|f| f.descriptor().name.clone()).unwrap_or_else(|| cand.agent_id.clone());
                            div()
                                .px_2()
                                .py_1()
                                .rounded(px(RADIUS_SM))
                                .border_1()
                                .border_color(ui.divider)
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(theme::TEXT_SM))
                                        .text_color(ui.foreground)
                                        .when(unavailable, |row| row.text_color(ui.dim))
                                        .child(if unavailable {
                                            trf("{0} is skipped for hidden chats", &[&label])
                                        } else {
                                            format!("{}. {label}", index + 1)
                                        }),
                                )
                                .when(index > 0, |row| {
                                    row.child(
                                        ui::icon_button(
                                            ("insp-agent-up", index),
                                            IconName::ArrowUp,
                                            ui,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.move_agent_up(index, cx);
                                            }),
                                        ),
                                    )
                                })
                        })),
                )
            })
            .when(!missing_agents.is_empty(), |sec| {
                sec.child(div().flex().flex_wrap().gap_1p5().children(
                    missing_agents.into_iter().enumerate().map(|(i, (aid, name))| {
                        chip_button(("insp-add-cand", i), format!("+ {name}"), false, ui).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.form_agents.push(flux_flow::AgentCandidate {
                                    agent_id: aid.clone(),
                                    reserve_5h_pct: 20,
                                    reserve_7d_pct: None,
                                });
                                this.on_form_edited(cx);
                            }),
                        )
                    }),
                ))
            })
    }

    /// The block's model and effort with the router choosing the agent: a class of its models
    /// («Fast», «Strong») and an effort every agent has.
    fn render_router_model_effort(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let models = [
            (None, tr("As in settings")),
            (Some(MODEL_FAST), tr("Fast")),
            (Some(MODEL_STRONG), tr("Strong")),
        ];
        let model_chips: Vec<AnyElement> = models
            .into_iter()
            .enumerate()
            .map(|(i, (value, label))| {
                let value = value.map(str::to_string);
                let active = self.form_model == value;
                chip_button(("insp-model", i), label, active, ui)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.form_model = value.clone();
                        this.on_form_edited(cx);
                    }))
                    .into_any_element()
            })
            .collect();
        let effort_chips: Vec<AnyElement> = [None, Some("low"), Some("medium"), Some("high")]
            .into_iter()
            .enumerate()
            .map(|(i, value)| {
                let label = value.map_or_else(
                    || tr("As in settings").to_string(),
                    |id| crate::agents::composer::effort_short(id, &[]),
                );
                let value = value.map(str::to_string);
                let active = self.form_effort == value;
                chip_button(("insp-effort", i), label, active, ui)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.form_effort = value.clone();
                        this.on_form_edited(cx);
                    }))
                    .into_any_element()
            })
            .collect();
        let row = |label: &'static str, chips: Vec<AnyElement>| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.text_muted)
                        .child(label),
                )
                .child(div().flex().flex_wrap().gap_1p5().children(chips))
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(row(tr("Model"), model_chips))
            .child(row(tr("Effort"), effort_chips))
            .into_any_element()
    }

    /// The block's model and effort: «As in settings» first, then what the agent's last check
    /// listed; with the router choosing the agent, a class of models.
    fn render_model_effort(&self, flow: &Flow, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let AgentSelection::Specific { agent_id } = &self.form_agent_selection else {
            return self.render_router_model_effort(ui, cx);
        };
        // A saved choice can become unavailable when the flow gains a private binding.
        // Keep it intact, but do not suggest its models or claim the step will run.
        if flow.private
            && let Some(factory) = crate::base::agent_registry::factory(agent_id, cx)
            && !factory.supports_private_sessions()
        {
            return div()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.warning)
                .child(trf(
                    "{0} isn't available for hidden chats yet — choose another agent.",
                    &[&factory.descriptor().name],
                ))
                .into_any_element();
        }
        // A pinned agent after a router: the router's choice doesn't reach this block.
        let pinned_hint = self
            .selected_node
            .as_ref()
            .is_some_and(|node| router_upstream(flow, node))
            .then(|| {
                let name = crate::base::agent_registry::display_name(agent_id, cx);
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.warning)
                    .child(trf(
                        "The router above doesn't choose this step's agent: it always runs on {0}.",
                        &[&name],
                    ))
            });
        let choices = self.agent_choices_for(agent_id, cx);
        let efforts_of = |model: Option<&str>| -> Vec<EffortOption> {
            model
                .and_then(|id| choices.models.iter().find(|m| m.id == id))
                .map_or_else(|| choices.efforts.clone(), |m| m.efforts.clone())
        };
        let efforts = efforts_of(self.form_model.as_deref());
        let models: Vec<(Option<String>, String, Vec<String>)> =
            std::iter::once((None, tr("As in settings").to_string(), None))
                .chain(choices.models.iter().map(|m| {
                    (
                        Some(m.id.clone()),
                        m.display_name.clone(),
                        Some(m.id.clone()),
                    )
                }))
                .map(|(value, label, id)| {
                    let allowed = efforts_of(id.as_deref())
                        .into_iter()
                        .map(|effort| effort.id)
                        .collect();
                    (value, label, allowed)
                })
                .collect();
        let row = |label: &'static str, chips: Vec<AnyElement>| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.text_muted)
                        .child(label),
                )
                .child(div().flex().flex_wrap().gap_1p5().children(chips))
        };
        let model_chips = models
            .into_iter()
            .enumerate()
            .map(|(i, (value, label, allowed))| {
                let active = self.form_model == value;
                chip_button(("insp-model", i), label, active, ui)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.form_model = value.clone();
                        // An effort the model doesn't have goes back to the settings'.
                        if this
                            .form_effort
                            .as_ref()
                            .is_some_and(|effort| !allowed.contains(effort))
                        {
                            this.form_effort = None;
                        }
                        this.on_form_edited(cx);
                    }))
                    .into_any_element()
            })
            .collect();
        let effort_chips: Vec<AnyElement> = if efforts.is_empty() {
            Vec::new()
        } else {
            std::iter::once((None, tr("As in settings").to_string()))
                .chain(efforts.iter().map(|e| {
                    (
                        Some(e.id.clone()),
                        crate::agents::composer::effort_short(&e.id, &efforts),
                    )
                }))
                .enumerate()
                .map(|(i, (value, label))| {
                    let active = self.form_effort == value;
                    chip_button(("insp-effort", i), label, active, ui)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.form_effort = value.clone();
                            this.on_form_edited(cx);
                        }))
                        .into_any_element()
                })
                .collect()
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .children(pinned_hint)
            .child(row(tr("Model"), model_chips))
            .when(!effort_chips.is_empty(), |col| {
                col.child(row(tr("Effort"), effort_chips))
            })
            .into_any_element()
    }

    /// What the agent offers, read once per inspector opening.
    fn agent_choices_for(&self, agent_id: &str, cx: &App) -> AgentChoices {
        if let Some(found) = self.agent_choices.borrow().get(agent_id) {
            return found.clone();
        }
        let choices = AgentChoices::of(agent_id, cx);
        self.agent_choices
            .borrow_mut()
            .insert(agent_id.to_string(), choices.clone());
        choices
    }

    fn render_agent_inspector(
        &self,
        flow: &Flow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let placeholders = flow_template_vars(flow);
        let scope_label = match &flow.scope {
            FlowScope::Global => tr("Global").to_string(),
            FlowScope::Project { project_id, .. } => project_id.clone(),
            FlowScope::ProjectGroup { group_id } => group_id.clone(),
        };
        let cur_agent = &self.form_agent_selection;
        let cur_sandbox = self.form_sandbox;
        let reuse_session = self.form_reuse_session;
        let cur_turns = self
            .agent_max_turns_input
            .read(cx)
            .text()
            .trim()
            .parse::<u32>()
            .unwrap_or(6);

        div()
            .flex()
            .flex_col()
            .child(
                insp_section(ui)
                    .child(ui::section_label(tr("Agent and sandbox"), ui))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1p5()
                            .child(
                                chip_button(
                                    "insp-agent-auto",
                                    tr("Auto"),
                                    matches!(cur_agent, AgentSelection::FromRouter),
                                    ui,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.form_agent_selection = AgentSelection::FromRouter;
                                    this.form_model = None;
                                    this.form_effort = None;
                                    this.on_form_edited(cx);
                                })),
                            )
                            .children(
                                crate::base::agent_registry::all_factories(cx)
                                    .into_iter()
                                    .filter(|f| !flow.private || f.supports_private_sessions())
                                    .enumerate()
                                    .map(|(i, factory)| {
                                        let desc = factory.descriptor();
                                        let aid = desc.id.as_str().to_string();
                                        let active = matches!(
                                            cur_agent,
                                            AgentSelection::Specific { agent_id } if agent_id == &aid
                                        );
                                        let short = desc.name.clone();
                                        chip_button(("insp-agent-spec", i), short, active, ui)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let other = !matches!(
                                                    &this.form_agent_selection,
                                                    AgentSelection::Specific { agent_id }
                                                        if agent_id == &aid
                                                );
                                                if other {
                                                    this.form_model = None;
                                                    this.form_effort = None;
                                                }
                                                this.form_agent_selection =
                                                    AgentSelection::Specific {
                                                        agent_id: aid.clone(),
                                                    };
                                                this.on_form_edited(cx);
                                            }))
                                    }),
                            ),
                    )
                    .child(self.render_model_effort(flow, ui, cx))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1p5()
                            .child(
                                chip_button(
                                    "insp-sandbox-ro",
                                    tr("Read-only"),
                                    cur_sandbox == SandboxProfile::ReadOnly,
                                    ui,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.form_sandbox = SandboxProfile::ReadOnly;
                                    this.on_form_edited(cx);
                                })),
                            )
                            .child(
                                chip_button(
                                    "insp-sandbox-plan",
                                    tr("Plan"),
                                    cur_sandbox == SandboxProfile::Plan,
                                    ui,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.form_sandbox = SandboxProfile::Plan;
                                    this.on_form_edited(cx);
                                })),
                            )
                            .child(
                                chip_button(
                                    "insp-sandbox-worktree",
                                    tr("Worktree + code"),
                                    cur_sandbox == SandboxProfile::WorktreeCode,
                                    ui,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.form_sandbox = SandboxProfile::WorktreeCode;
                                    this.on_form_edited(cx);
                                })),
                            ),
                    )
                    .when(cur_sandbox == SandboxProfile::WorktreeCode, |sec| {
                        let allow_push = self.form_allow_git_push;
                        sec.child(
                            div()
                                .p_2()
                                .rounded(px(RADIUS_SM))
                                .bg(UiColors::tint(ui.warning, 0.08))
                                .border_1()
                                .border_color(UiColors::tint(ui.warning, 0.32))
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.text_muted)
                                .child(tr(
                                    "Edits files strictly inside an isolated git worktree (place a Git worktree block before this node). External text always blocks autonomous git push.",
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(theme::TEXT_SM))
                                        .text_color(ui.foreground)
                                        .child(tr("Allow git push (non-protected branches)")),
                                )
                                .child(div().flex_none().child(
                                    ui::switch("insp-allow-git-push", allow_push, ui).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.form_allow_git_push = !allow_push;
                                            this.on_form_edited(cx);
                                        }),
                                    ),
                                )),
                        )
                        .child(insp_field(
                            tr("Protected branches (comma-separated)"),
                            self.agent_protected_branches_input.clone(),
                            ui,
                        ))
                    })
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(insp_field(
                                tr("Max turns"),
                                self.agent_max_turns_input.clone(),
                                ui,
                            ))
                            .child(insp_field(
                                tr("Timeout (sec)"),
                                self.agent_timeout_input.clone(),
                                ui,
                            )),
                    )
                    .child(
                        div().flex().flex_wrap().gap_1().children(
                            [(1u32, tr("1 (router)")), (4, "4"), (8, "8"), (12, "12")]
                                .into_iter()
                                .enumerate()
                                .map(|(i, (val, lbl))| {
                                    chip_button(
                                        ("insp-turns-preset", i),
                                        lbl,
                                        cur_turns == val,
                                        ui,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.agent_max_turns_input.update(cx, |inp, cx| {
                                            inp.set_text(&val.to_string(), cx);
                                        });
                                        if val == 1 {
                                            this.form_reuse_session = false;
                                        }
                                        this.on_form_edited(cx);
                                    }))
                                }),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.foreground)
                                    .child(tr("Reuse session per chat or task")),
                            )
                            .child(div().flex_none().child(
                                ui::switch("insp-reuse-session", reuse_session, ui).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.form_reuse_session = !reuse_session;
                                        this.on_form_edited(cx);
                                    }),
                                ),
                            )),
                    )
                    .child(readonly_kv(tr("Scope"), &scope_label, ui)),
            )
            .child(
                insp_section(ui)
                    .child(ui::section_label(tr("Routing branches"), ui))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(tr(
                                "Leave empty for a single “finished” output, or add branches to turn this block into an AI router.",
                            )),
                    )
                    .when(!self.form_branches.is_empty(), |sec| {
                        sec.child(div().flex().flex_wrap().gap_1p5().children(
                            self.form_branches.iter().enumerate().map(|(i, branch)| {
                                let is_def = self.form_default_port == *branch;
                                let br_def = branch.clone();
                                let br_rm = branch.clone();
                                div()
                                    .px_2()
                                    .py(px(3.))
                                    .rounded(px(RADIUS_SM))
                                    .border_1()
                                    .border_color(if is_def {
                                        UiColors::tint(ui.accent, 0.55)
                                    } else {
                                        ui.input_border
                                    })
                                    .bg(if is_def {
                                        ui.accent_soft
                                    } else {
                                        ui.input_background
                                    })
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .id(("branch-set-default", i))
                                            .text_size(px(theme::TEXT_XS))
                                            .font_weight(if is_def {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if is_def {
                                                ui.accent_text
                                            } else {
                                                ui.foreground
                                            })
                                            .cursor_pointer()
                                            .tooltip(ui::tooltip(tr("Set as default branch"), None))
                                            .child(if is_def {
                                                format!("{} · {}", port_label(branch), tr("default"))
                                            } else {
                                                port_label(branch).to_string()
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.form_default_port = br_def.clone();
                                                this.on_form_edited(cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id(("branch-remove", i))
                                            .cursor_pointer()
                                            .child(icon(IconName::Close, ui.dim).size(px(10.)))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.remove_agent_branch(&br_rm, cx);
                                            })),
                                    )
                            }),
                        ))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(self.branch_add_input.clone()),
                            )
                            .child(
                                ui::text_button("insp-add-branch", tr("Add"), false, ui).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        let raw = this.branch_add_input.read(cx).text();
                                        this.add_agent_branch(&raw, cx);
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                chip_button(
                                    "branch-preset-tg",
                                    tr("reply / ignore"),
                                    false,
                                    ui,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.form_branches =
                                        vec!["reply".into(), "ignore".into()];
                                    this.form_default_port = "ignore".into();
                                    this.on_form_edited(cx);
                                })),
                            )
                            .child(
                                chip_button(
                                    "branch-preset-yt",
                                    tr("answer / fix"),
                                    false,
                                    ui,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.form_branches =
                                        vec!["answer".into(), "fix".into()];
                                    this.form_default_port = "answer".into();
                                    this.on_form_edited(cx);
                                })),
                            )
                            .when(!self.form_branches.is_empty(), |row| {
                                row.child(
                                    chip_button("branch-preset-clear", tr("Clear"), false, ui)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.form_branches.clear();
                                            this.form_default_port = "done".into();
                                            this.on_form_edited(cx);
                                        })),
                                )
                            }),
                    ),
            )
            .child(
                insp_section(ui)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(ui::section_label(tr("Agent prompt"), ui))
                            .child(ui::badge(
                                trf("≤ {0} turns", &[&cur_turns.to_string()]),
                                ui.text_muted,
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .p_2()
                            .rounded(px(RADIUS_SM))
                            .border_1()
                            .border_color(ui.input_border)
                            .bg(ui.input_background)
                            .child(self.prompt_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .children(placeholders.iter().enumerate().map(|(i, &var)| {
                                div()
                                    .id(("insert-var", i))
                                    .px_1p5()
                                    .py(px(2.))
                                    .rounded(px(RADIUS_XS))
                                    .bg(ui.accent_soft)
                                    .border_1()
                                    .border_color(UiColors::tint(ui.accent, 0.30))
                                    .font_family(theme::code_font())
                                    .text_size(px(10.5))
                                    .text_color(ui.accent_text)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(ui.accent).text_color(ui.on_accent))
                                    .tooltip(ui::tooltip(tr("Insert variable into prompt"), None))
                                    .child(var)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.prompt_input
                                            .update(cx, |input, cx| input.insert(var, cx));
                                    }))
                            })),
                    ),
            )
    }

    fn render_approval_fields_section(
        &self,
        flow: &Flow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let allow_edit = self.form_allow_edit;
        let vars = flow_template_vars(flow);
        insp_section(ui)
            .child(ui::section_label(tr("Templates"), ui))
            .child(insp_field(
                tr("Card title"),
                self.approval_title_input.clone(),
                ui,
            ))
            .child(insp_field(
                tr("Channel"),
                self.approval_channel_input.clone(),
                ui,
            ))
            .child(insp_field(
                tr("Target"),
                self.approval_target_input.clone(),
                ui,
            ))
            .child(insp_field(
                tr("Draft"),
                self.approval_body_input.clone(),
                ui,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.foreground)
                            .child(tr("Allow editing draft before sending")),
                    )
                    .child(div().flex_none().child(
                        ui::switch("insp-allow-edit", allow_edit, ui).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.form_allow_edit = !allow_edit;
                                this.on_form_edited(cx);
                            },
                        )),
                    )),
            )
            .child(render_copyable_var_chips("appr-var", vars, ui, cx))
    }

    fn render_plugin_action_inspector(
        &self,
        flow: &Flow,
        cfg: &flux_flow::PluginActionConfig,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let has_schema_fields = !self.action_params.is_empty();
        let raw_mode = self.action_raw_json_mode || !has_schema_fields;
        let raw_text = self.action_raw_json_input.read(cx).text();
        let raw_invalid =
            !raw_text.trim().is_empty() && serde_json::from_str::<Value>(raw_text.trim()).is_err();
        let vars = flow_template_vars(flow);
        // The target argument has its own picker above.
        let target_arg =
            catalog::tool_target_arg(&cfg.plugin_id, &cfg.tool_name, cx).map(|t| t.field);

        insp_section(ui)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(ui::section_label(tr("Action"), ui))
                    .when(has_schema_fields, |row| {
                        row.child(
                            chip_button(
                                "action-toggle-json",
                                if raw_mode { tr("Fields") } else { "JSON" },
                                false,
                                ui,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_action_raw_json_mode(cx);
                            })),
                        )
                    }),
            )
            .child(readonly_kv(
                tr("Plugin"),
                &plugin_short_name(&cfg.plugin_id, cx),
                ui,
            ))
            .child(readonly_kv(tr("Tool"), &cfg.tool_name, ui))
            .when(!raw_mode, |sec| {
                sec.children(
                    self.action_params
                        .iter()
                        .enumerate()
                        .filter(|(_, param)| target_arg.as_deref() != Some(param.name.as_str()))
                        .map(|(i, param)| {
                            render_param_field(
                                ("act-param", i),
                                param,
                                ui,
                                cx.listener(move |this, _, _, cx| {
                                    this.action_last_focused_param = Some(i);
                                    cx.notify();
                                }),
                            )
                        }),
                )
            })
            .when(raw_mode, |sec| {
                sec.child(insp_field(
                    tr("Arguments JSON"),
                    self.action_raw_json_input.clone(),
                    ui,
                ))
                .when(raw_invalid, |s| {
                    s.child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.error)
                            .child(tr("Invalid JSON — keeping previous arguments until fixed")),
                    )
                })
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(vars.iter().enumerate().map(|(i, &var)| {
                        div()
                            .id(("act-var-chip", i))
                            .px_1p5()
                            .py(px(2.))
                            .rounded(px(RADIUS_XS))
                            .bg(ui.accent_soft)
                            .border_1()
                            .border_color(UiColors::tint(ui.accent, 0.30))
                            .font_family(theme::code_font())
                            .text_size(px(10.5))
                            .text_color(ui.accent_text)
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.accent).text_color(ui.on_accent))
                            .tooltip(ui::tooltip(
                                tr("Insert into active parameter or copy"),
                                None,
                            ))
                            .child(var)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(var.to_string()));
                                if !this.action_raw_json_mode
                                    && let Some(idx) = this
                                        .action_last_focused_param
                                        .or_else(|| (!this.action_params.is_empty()).then_some(0))
                                    && let Some(field) = this.action_params.get(idx)
                                {
                                    field.input.update(cx, |inp, cx| {
                                        let mut cur = inp.text();
                                        cur.push_str(var);
                                        inp.set_text(&cur, cx);
                                    });
                                }
                            }))
                    })),
            )
    }

    fn render_flux_op_inspector(
        &self,
        flow: &Flow,
        op: &flux_flow::FluxOpConfig,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let vars = flow_template_vars(flow);
        let flag = self.fluxop_bool_flag;
        match op {
            flux_flow::FluxOpConfig::Notify { .. } => insp_section(ui)
                .child(ui::section_label(tr("Notification / Flux Remote"), ui))
                .child(insp_field(
                    tr("Title"),
                    self.fluxop_primary_input.clone(),
                    ui,
                ))
                .child(insp_field(
                    tr("Message"),
                    self.fluxop_secondary_input.clone(),
                    ui,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(theme::TEXT_SM))
                                        .text_color(ui.foreground)
                                        .child(tr("Also send to Flux Remote")),
                                )
                                .child(
                                    div()
                                        .text_size(px(theme::TEXT_XS))
                                        .text_color(ui.dim)
                                        .child(tr(
                                            "Forwards this report to your Telegram bot in addition to Flux notifications",
                                        )),
                                ),
                        )
                        .child(div().flex_none().child(
                            ui::switch("insp-notify-remote", flag, ui).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.fluxop_bool_flag = !flag;
                                    this.on_form_edited(cx);
                                },
                            )),
                        )),
                )
                .child(
                    div().flex().flex_wrap().gap_1().children(
                        vars.iter().enumerate().map(|(i, &var)| {
                            div()
                                .id(("notify-var-chip", i))
                                .px_1p5()
                                .py(px(2.))
                                .rounded(px(RADIUS_XS))
                                .bg(ui.accent_soft)
                                .border_1()
                                .border_color(UiColors::tint(ui.accent, 0.30))
                                .font_family(theme::code_font())
                                .text_size(px(10.5))
                                .text_color(ui.accent_text)
                                .cursor_pointer()
                                .hover(move |s| s.bg(ui.accent).text_color(ui.on_accent))
                                .tooltip(ui::tooltip(tr("Insert into message"), None))
                                .child(var)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.fluxop_secondary_input.update(cx, |inp, cx| {
                                        let mut cur = inp.text();
                                        if !cur.is_empty() && !cur.ends_with(' ') {
                                            cur.push(' ');
                                        }
                                        cur.push_str(var);
                                        inp.set_text(&cur, cx);
                                    });
                                }))
                        }),
                    ),
                ),
            flux_flow::FluxOpConfig::ProjectCheck { .. } => insp_section(ui)
                .child(ui::section_label(tr("Project check"), ui))
                .child(insp_field(
                    tr("Command"),
                    self.fluxop_primary_input.clone(),
                    ui,
                ))
                .child(insp_field(
                    tr("Timeout (sec)"),
                    self.fluxop_secondary_input.clone(),
                    ui,
                ))
                .child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.dim)
                        .child(tr(
                            "Runs in the resolved project or isolated worktree with a shared build cache. Non-zero exit routes to the “failed” port.",
                        )),
                ),
            flux_flow::FluxOpConfig::GitWorktree { .. } => insp_section(ui)
                .child(ui::section_label(tr("Git worktree"), ui))
                .child(insp_field(
                    tr("Branch template"),
                    self.fluxop_primary_input.clone(),
                    ui,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.foreground)
                                .child(tr("Remove worktree after run")),
                        )
                        .child(div().flex_none().child(
                            ui::switch("insp-wt-cleanup", flag, ui).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.fluxop_bool_flag = !flag;
                                    this.on_form_edited(cx);
                                },
                            )),
                        )),
                )
                .child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.dim)
                        .child(tr(
                            "Creates an isolated git worktree under Flux storage so downstream agents and checks never touch your active branch.",
                        )),
                ),
            flux_flow::FluxOpConfig::RouteProjectGroup => {
                let groups = self.project_groups(cx);
                let active_group = match &flow.scope {
                    FlowScope::ProjectGroup { group_id } => {
                        groups.iter().find(|g| &g.id == group_id).cloned()
                    }
                    _ => None,
                };
                insp_section(ui)
                    .child(ui::section_label(tr("Project routing"), ui))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(match &active_group {
                                Some(g) => trf(
                                    "Group “{0}”: {1} projects, {2} routing rules.",
                                    &[
                                        &g.name,
                                        &g.projects.len().to_string(),
                                        &g.rules.len().to_string(),
                                    ],
                                ),
                                None => tr(
                                    "Select a project group in Flow settings so this block can route incoming events to the matching repository.",
                                )
                                .to_string(),
                            }),
                    )
                    .child(div().flex().child(
                        ui::text_button(
                            "insp-route-open-flow-settings",
                            tr("Configure project groups"),
                            false,
                            ui,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_flow_settings(cx);
                        })),
                    ))
            }
        }
    }

    fn render_approval_trust_section(
        &self,
        flow_private: bool,
        autonomy_valid: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let require_approval =
            self.form_approval_mode == ApprovalMode::RequireApproval || !autonomy_valid;
        let show_revoked_badge = require_approval && self.autonomy_revoked_notice;
        let box_tint = if require_approval {
            ui.warning
        } else {
            ui.success
        };
        let mode_hint = if !require_approval {
            tr("Replies go directly to the triggering chat or task without a confirmation card.")
        } else if flow_private {
            tr(
                "Hidden-chat drafts appear only inside that hidden chat in FluxGram after entering your passphrase. Pulse and the remote bot show only a masked reminder.",
            )
        } else {
            tr("Drafts pause in the Pulse and remote bot until you click Send or Reject.")
        };

        insp_section(ui)
            .child(ui::section_label(tr("Approval and action"), ui))
            .child(
                div()
                    .p_2p5()
                    .rounded(px(RADIUS_MD))
                    .border_1()
                    .border_color(UiColors::tint(box_tint, 0.34))
                    .bg(UiColors::tint(box_tint, 0.07))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(theme::TEXT_SM))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(ui.foreground)
                                            .child(if require_approval {
                                                tr("With approval")
                                            } else {
                                                tr("Full autonomy")
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(theme::TEXT_XS))
                                            .text_color(ui.text_muted)
                                            .child(mode_hint),
                                    ),
                            )
                            .child(
                                ui::switch("insp-autonomy-switch", !require_approval, ui).on_click(
                                    cx.listener(move |this, _, window, cx| {
                                        if require_approval {
                                            this.request_full_autonomy(window, cx);
                                        } else {
                                            this.revoke_full_autonomy_now(cx);
                                        }
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(tr("Applies to all approval and send blocks in this flow.")),
                    )
                    .when(!require_approval || show_revoked_badge, |box_el| {
                        box_el.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1p5()
                                .when(!require_approval, |r| {
                                    r.child(ui::badge(tr("Confirmed"), ui.success))
                                })
                                .when(show_revoked_badge, |r| {
                                    r.child(ui::badge(tr("Autonomy reset"), ui.warning))
                                }),
                        )
                    }),
            )
    }

    // --- Node Data (I/O) Tab ---

    fn render_node_data_tab(
        &self,
        body: gpui::Stateful<gpui::Div>,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let step_io = self.step_io_for_node(flow, node, trace, cx);
        let node_failed = trace
            .and_then(|t| t.nodes.get(&node.id))
            .is_some_and(|b| b.state == crate::flows::service::LiveNodeState::Failed);

        if self.run_is_private(flow, trace, cx) {
            let step_error = step_io.as_ref().and_then(|r| r.error.as_deref());
            return body.child(
                insp_section(ui)
                    .children(step_error.map(|err| self.render_step_error_box(err, ui, cx)))
                    .when(step_error.is_none() && node_failed, |sec| {
                        sec.child(
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.text_muted)
                                .child(tr("Full error text is only kept until Flux quits.")),
                        )
                    })
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(tr("This run is private — its data isn't shown.")),
                    ),
            );
        }

        let Some(record) = step_io else {
            if node_failed {
                let summary = trace
                    .and_then(|t| t.run_id.as_ref())
                    .and_then(|run_id| {
                        self.model(cx)?
                            .read(cx)
                            .recent_runs()
                            .iter()
                            .find(|r| &r.run_id == run_id)
                            .map(|r| localized_run_summary(&r.summary))
                    })
                    .filter(|s| !s.is_empty());
                return body.child(
                    insp_section(ui)
                        .children(summary.map(|s| self.render_step_error_box(&s, ui, cx)))
                        .child(
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.text_muted)
                                .child(tr("Full error text is only kept until Flux quits.")),
                        ),
                );
            }
            return body.child(
                insp_section(ui)
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(tr(
                                "Run a Dry Run or select a recent run in Pulse to inspect step input and output.",
                            )),
                    )
                    .child(
                        div().flex().child(
                            ui::text_button("insp-data-dry-run", tr("Run Dry Run"), false, ui)
                                .on_click(cx.listener(|this, _, _, cx| this.trigger_dry_run(cx))),
                        ),
                    ),
            );
        };

        let in_json = truncate_json_display(
            &serde_json::to_string_pretty(&record.input)
                .unwrap_or_else(|_| record.input.to_string()),
        );
        let out_json = truncate_json_display(
            &serde_json::to_string_pretty(&record.output)
                .unwrap_or_else(|_| record.output.to_string()),
        );
        let is_agent_node = matches!(node.kind, NodeKind::Agent(_));
        let var_prefix = match node.kind {
            NodeKind::Trigger(_) => "trigger",
            _ => "last",
        };
        let vars = extract_template_vars(var_prefix, &record.output);

        body.child(
            insp_section(ui).child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .child(ui::badge(format_duration_ms(record.duration_ms), ui.accent))
                    .children(
                        record
                            .port_taken
                            .as_deref()
                            .map(|p| ui::badge(port_label_for_node(&node.kind, p), ui.success)),
                    )
                    .children(
                        record
                            .error
                            .as_ref()
                            .map(|_| ui::badge(tr("Failed"), ui.error)),
                    ),
            ),
        )
        .children(
            record
                .error
                .as_deref()
                .map(|err| insp_section(ui).child(self.render_step_error_box(err, ui, cx))),
        )
        .child(
            insp_section(ui)
                .child(ui::section_label(tr("Input data"), ui))
                .child(json_box(&in_json, ui)),
        )
        .child(
            insp_section(ui)
                .child(ui::section_label(tr("Output data"), ui))
                .child(json_box(&out_json, ui)),
        )
        .when(!vars.is_empty(), |col| {
            col.child(
                insp_section(ui)
                    .child(ui::section_label(tr("Variables"), ui))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.dim)
                            .child(tr("Click to insert into prompt or copy")),
                    )
                    .child(div().flex().flex_wrap().gap_1().children(
                        vars.into_iter().enumerate().map(|(i, var)| {
                            let var_click = var.clone();
                            div()
                                .id(("io-var-chip", i))
                                .px_1p5()
                                .py(px(2.))
                                .rounded(px(RADIUS_XS))
                                .bg(ui.accent_soft)
                                .border_1()
                                .border_color(UiColors::tint(ui.accent, 0.30))
                                .font_family(theme::code_font())
                                .text_size(px(10.5))
                                .text_color(ui.accent_text)
                                .cursor_pointer()
                                .hover(move |s| s.bg(ui.accent).text_color(ui.on_accent))
                                .child(var)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        var_click.clone(),
                                    ));
                                    // Only insert into the prompt editor when inspecting an Agent
                                    // block; on other blocks copy to clipboard without mutating
                                    // the hidden prompt or revoking full autonomy.
                                    if is_agent_node {
                                        this.prompt_input
                                            .update(cx, |input, cx| input.insert(&var_click, cx));
                                    }
                                }))
                        }),
                    )),
            )
        })
    }

    /// Renders a step error banner with a Copy action on the Inspector's Data tab.
    fn render_step_error_box(&self, err: &str, ui: UiColors, cx: &mut Context<Self>) -> gpui::Div {
        let err_owned = err.to_string();
        let err_copy = err_owned.clone();
        div()
            .p_2()
            .rounded(px(RADIUS_SM))
            .bg(UiColors::tint(ui.error, 0.12))
            .border_1()
            .border_color(UiColors::tint(ui.error, 0.36))
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.error)
                            .child(tr("Error")),
                    )
                    .child(
                        ui::text_button("insp-copy-step-error", tr("Copy"), false, ui).on_click(
                            cx.listener(move |_, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(err_copy.clone()));
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.error)
                    .child(err_owned),
            )
    }

    /// The inspected run is private (plugin API 0.9): a private flow's, or a run Flux recorded as
    /// private — its steps keep no data to show.
    fn run_is_private(&self, flow: &Flow, trace: Option<&ResolvedTrace>, cx: &App) -> bool {
        if flow.private {
            return true;
        }
        let Some(model) = self.model(cx) else {
            return false;
        };
        let m = model.read(cx);
        trace.and_then(|t| t.run_id.as_ref()).is_some_and(|run_id| {
            m.run_io_for(run_id).is_some_and(|io| io.private)
                || m.recent_runs()
                    .iter()
                    .any(|r| &r.run_id == run_id && r.private)
        })
    }

    fn step_io_for_node(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        cx: &App,
    ) -> Option<StepIoRecord> {
        let model = self.model(cx)?;
        let m = model.read(cx);
        if let Some(t) = trace {
            if let Some(run_id) = t.run_id.as_ref() {
                if let Some(io) = m.run_io_for(run_id)
                    && let Some(step) = io.steps.iter().rev().find(|s| s.node_id == node.id)
                {
                    return Some(step.clone());
                }
                if t.is_dry_run
                    && let Some(report) = m.last_dry_run(&flow.id)
                    && &report.run_id == run_id
                    && let Some(step) = report.steps.iter().rev().find(|s| s.node_id == node.id)
                {
                    return Some(step.clone());
                }
            }
            // Never silently substitute an unrelated Dry Run when inspecting a specific real run.
            return None;
        }
        if let Some(report) = m.last_dry_run(&flow.id)
            && let Some(step) = report.steps.iter().rev().find(|s| s.node_id == node.id)
        {
            return Some(step.clone());
        }
        None
    }

    // --- Flow Settings Body (when HUD settings gear clicked) ---

    fn render_flow_settings_body(
        &self,
        body: gpui::Stateful<gpui::Div>,
        flow: &Flow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let model = self.model(cx);
        let dry_run_busy = model
            .as_ref()
            .is_some_and(|m| m.read(cx).is_dry_run_busy(&flow.id));
        let last_dry_run = model
            .as_ref()
            .and_then(|m| m.read(cx).last_dry_run(&flow.id).cloned());
        let last_error = model
            .as_ref()
            .and_then(|m| m.read(cx).last_error().map(str::to_string));
        let groups = self.project_groups(cx);
        let cur_scope = &self.form_scope;
        let is_global = matches!(cur_scope, FlowScope::Global);
        let is_project = matches!(cur_scope, FlowScope::Project { .. });
        let is_group = matches!(cur_scope, FlowScope::ProjectGroup { .. });
        let selected_group_id = match cur_scope {
            FlowScope::ProjectGroup { group_id } => Some(group_id.clone()),
            _ => None,
        };
        let active_group = selected_group_id
            .as_deref()
            .and_then(|gid| groups.iter().find(|g| g.id == gid))
            .cloned();
        let current_project_root = self.project_root.clone();

        body.children(last_error.map(|err| {
            insp_section(ui).child(
                div()
                    .p_2()
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .border_color(UiColors::tint(ui.error, 0.45))
                    .bg(UiColors::tint(ui.error, 0.1))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.error)
                    .child(div().flex_1().child(err))
                    .child(
                        ui::icon_button("dismiss-flow-error", IconName::Close, ui).on_click(
                            cx.listener(|this, _, _, cx| {
                                if let Some(model) = this.model(cx) {
                                    model.update(cx, |m, cx| m.clear_error(cx));
                                }
                            }),
                        ),
                    ),
            )
        }))
        .child(
            insp_section(ui)
                .child(ui::section_label(tr("Flow settings"), ui))
                .child(insp_field(tr("Flow name"), self.name_input.clone(), ui))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_size(px(theme::TEXT_XS))
                                .text_color(ui.text_muted)
                                .child(tr("Scope")),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1p5()
                                .child(
                                    chip_button("scope-global", tr("Global"), is_global, ui)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.form_scope = FlowScope::Global;
                                            this.on_form_edited(cx);
                                        })),
                                )
                                .child(
                                    chip_button(
                                        "scope-project",
                                        tr("Current project"),
                                        is_project,
                                        ui,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(root) = this.project_root.clone() {
                                            let pid = root
                                                .file_name()
                                                .map(|n| n.to_string_lossy().into_owned())
                                                .filter(|s| !s.is_empty())
                                                .unwrap_or_else(|| "project".to_string());
                                            this.form_scope = FlowScope::Project {
                                                project_id: pid,
                                                path: root,
                                            };
                                            this.on_form_edited(cx);
                                        } else {
                                            this.show_notice(
                                                tr("Open a project folder first to bind this flow to it"),
                                                true,
                                                cx,
                                            );
                                        }
                                    })),
                                )
                                .child(
                                    chip_button(
                                        "scope-group",
                                        tr("Project group"),
                                        is_group,
                                        ui,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let groups = this.project_groups(cx);
                                        let gid = groups
                                            .first()
                                            .map(|g| g.id.clone())
                                            .unwrap_or_default();
                                        this.form_scope = FlowScope::ProjectGroup { group_id: gid };
                                        this.on_form_edited(cx);
                                    })),
                                ),
                        )
                        .when_some(
                            match cur_scope {
                                FlowScope::Project { path, .. } => {
                                    Some(path.display().to_string())
                                }
                                _ => None,
                            },
                            |col, path_str| col.child(readonly_kv(tr("Folder"), &path_str, ui)),
                        ),
                ),
        )
        .when(is_group, |b| {
            b.child(self.render_project_groups_section(
                &groups,
                active_group.as_ref(),
                current_project_root.as_deref(),
                ui,
                cx,
            ))
        })
        .child(self.render_dry_run_inspector_section(dry_run_busy, last_dry_run.as_ref(), ui, cx))
        .child(
            insp_section(ui).child(
                div()
                    .id("insp-delete-flow")
                    .h(px(28.))
                    .px_3()
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .border_color(UiColors::tint(ui.error, 0.42))
                    .bg(UiColors::tint(ui.error, 0.12))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1p5()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.error)
                    .cursor_pointer()
                    .hover(move |s| s.bg(UiColors::tint(ui.error, 0.22)))
                    .child(icon(IconName::Trash, ui.error).size(px(13.)))
                    .child(tr("Delete flow"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.request_delete_selected(window, cx);
                    })),
            ),
        )
    }

    fn render_project_groups_section(
        &self,
        groups: &[flux_flow::ProjectGroup],
        active: Option<&flux_flow::ProjectGroup>,
        current_project_root: Option<&std::path::Path>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active_id = active.map(|g| g.id.clone());
        insp_section(ui)
            .child(ui::section_label(tr("Project groups"), ui))
            .when(!groups.is_empty(), |sec| {
                sec.child(div().flex().flex_wrap().gap_1p5().children(
                    groups.iter().enumerate().map(|(i, group)| {
                        let gid = group.id.clone();
                        let selected = active_id.as_deref() == Some(group.id.as_str());
                        chip_button(("pg-select", i), group.name.clone(), selected, ui).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.form_scope = FlowScope::ProjectGroup {
                                    group_id: gid.clone(),
                                };
                                this.on_form_edited(cx);
                            }),
                        )
                    }),
                ))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(self.group_name_input.clone()),
                    )
                    .child(
                        ui::text_button("pg-create", tr("Create"), false, ui).on_click(
                            cx.listener(|this, _, _, cx| {
                                let name = this.group_name_input.read(cx).text();
                                this.create_project_group(&name, cx);
                            }),
                        ),
                    ),
            )
            .when_some(active.cloned(), |sec, group| {
                let gid_del = group.id.clone();
                let gid_add_cur = group.id.clone();
                let gid_add_path = group.id.clone();
                let gid_add_rule = group.id.clone();
                let rule_target = self
                    .group_rule_target_project
                    .clone()
                    .filter(|t| group.projects.iter().any(|p| &p.id == t))
                    .or_else(|| group.projects.first().map(|p| p.id.clone()));
                let cur_path_str = current_project_root.map(|p| p.display().to_string());
                let cur_already_in = current_project_root
                    .is_some_and(|root| group.projects.iter().any(|p| p.path == root));

                sec.child(
                    div()
                        .p_2()
                        .rounded(px(RADIUS_SM))
                        .bg(ui.input_background)
                        .border_1()
                        .border_color(ui.divider)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(theme::TEXT_XS))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(ui.foreground)
                                        .child(trf(
                                            "Repositories ({0})",
                                            &[&group.projects.len().to_string()],
                                        )),
                                )
                                .child(
                                    ui::icon_button("pg-delete", IconName::Trash, ui)
                                        .tooltip(ui::tooltip(tr("Delete group"), None))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.delete_project_group(&gid_del, cx);
                                        })),
                                ),
                        )
                        .children(group.projects.iter().enumerate().map(|(pi, proj)| {
                            let is_def = group.default_project.as_deref() == Some(proj.id.as_str());
                            let gid_def = group.id.clone();
                            let pid_def = proj.id.clone();
                            let gid_rm = group.id.clone();
                            let pid_rm = proj.id.clone();
                            div()
                                .px_2()
                                .py_1()
                                .rounded(px(RADIUS_XS))
                                .bg(ui.island)
                                .border_1()
                                .border_color(ui.divider)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_1p5()
                                .child(
                                    div()
                                        .id(("pg-proj-def", pi))
                                        .flex_1()
                                        .min_w_0()
                                        .cursor_pointer()
                                        .tooltip(ui::tooltip(tr("Set as default project"), None))
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(theme::TEXT_XS))
                                                .font_weight(if is_def {
                                                    FontWeight::SEMIBOLD
                                                } else {
                                                    FontWeight::MEDIUM
                                                })
                                                .text_color(if is_def {
                                                    ui.accent_text
                                                } else {
                                                    ui.foreground
                                                })
                                                .child(if is_def {
                                                    format!("{} · {}", proj.name, tr("default"))
                                                } else {
                                                    proj.name.clone()
                                                }),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .font_family(theme::code_font())
                                                .text_size(px(10.))
                                                .text_color(ui.dim)
                                                .child(proj.path.display().to_string()),
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_group_default_project(&gid_def, &pid_def, cx);
                                        })),
                                )
                                .child(
                                    ui::icon_button(("pg-proj-rm", pi), IconName::Close, ui)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.remove_project_from_group(&gid_rm, &pid_rm, cx);
                                        })),
                                )
                        }))
                        .when_some(
                            cur_path_str.filter(|_| !cur_already_in),
                            |card, path_str| {
                                card.child(
                                    div().flex().child(
                                        chip_button(
                                            "pg-add-current-proj",
                                            tr("+ Add current project"),
                                            false,
                                            ui,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.add_project_to_group(
                                                    &gid_add_cur,
                                                    &path_str,
                                                    cx,
                                                );
                                            }),
                                        ),
                                    ),
                                )
                            },
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(self.group_project_path_input.clone()),
                                )
                                .child(
                                    ui::text_button("pg-add-proj", tr("Add"), false, ui).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            let path =
                                                this.group_project_path_input.read(cx).text();
                                            this.add_project_to_group(&gid_add_path, &path, cx);
                                        }),
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .pt_1()
                                .border_t_1()
                                .border_color(ui.divider)
                                .text_size(px(theme::TEXT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ui.foreground)
                                .child(tr("Routing rules")),
                        )
                        .children(group.rules.iter().enumerate().map(|(ri, rule)| {
                            let gid_r = group.id.clone();
                            let target_name = group
                                .projects
                                .iter()
                                .find(|p| p.id == rule.project_id)
                                .map(|p| p.name.as_str())
                                .unwrap_or(rule.project_id.as_str());
                            div()
                                .px_2()
                                .py_1()
                                .rounded(px(RADIUS_XS))
                                .bg(ui.island)
                                .border_1()
                                .border_color(ui.divider)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_1()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_family(theme::code_font())
                                        .text_size(px(10.5))
                                        .text_color(ui.foreground)
                                        .child(format!(
                                            "{} = {} → {}",
                                            rule.field, rule.equals, target_name
                                        )),
                                )
                                .child(
                                    ui::icon_button(("pg-rule-rm", ri), IconName::Close, ui)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.remove_rule_from_group(&gid_r, ri, cx);
                                        })),
                                )
                        }))
                        .when(!group.projects.is_empty(), |card| {
                            card.child(
                                div()
                                    .flex()
                                    .gap_1p5()
                                    .child(insp_field(
                                        tr("Field"),
                                        self.group_rule_field_input.clone(),
                                        ui,
                                    ))
                                    .child(insp_field(
                                        tr("Equals"),
                                        self.group_rule_equals_input.clone(),
                                        ui,
                                    )),
                            )
                            .child(div().flex().flex_wrap().items_center().gap_1().children(
                                group.projects.iter().enumerate().map(|(pi, proj)| {
                                    let pid = proj.id.clone();
                                    let sel = rule_target.as_deref() == Some(proj.id.as_str());
                                    chip_button(("pg-rule-proj", pi), proj.name.clone(), sel, ui)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.group_rule_target_project = Some(pid.clone());
                                            cx.notify();
                                        }))
                                }),
                            ))
                            .child(div().flex().child(
                                ui::text_button("pg-add-rule", tr("Add rule"), false, ui).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.add_rule_to_group(&gid_add_rule, cx);
                                    }),
                                ),
                            ))
                        }),
                )
            })
    }

    fn render_dry_run_inspector_section(
        &self,
        busy: bool,
        report: Option<&DryRunReport>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        insp_section(ui)
            .child(ui::section_label(tr("Dry Run"), ui))
            .child(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.dim)
                    .child(tr("Simulates the flow without sending external messages")),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(self.dry_run_input.clone()),
            )
            .child(div().flex().child(if busy {
                ui::busy_button("dry-run-insp", Some(tr("Running…").into()), false, ui)
                    .into_any_element()
            } else {
                ui::primary_button("dry-run-insp", tr("Run test"), true, ui)
                    .on_click(cx.listener(|this, _, _, cx| this.trigger_dry_run(cx)))
                    .into_any_element()
            }))
            .children(report.map(|report| {
                let status_color = match report.status {
                    RunStatus::Completed => ui.success,
                    RunStatus::Paused => ui.warning,
                    RunStatus::Failed => ui.error,
                    _ => ui.info,
                };
                let draft_preview = report
                    .simulated_approvals
                    .first()
                    .map(|a| a.draft_text.clone());
                div()
                    .p_2p5()
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .border_color(ui.divider)
                    .bg(ui.input_background)
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .child(ui::badge(run_status_label(&report.status), status_color))
                            .children(
                                report.selected_agent.as_ref().map(|a| {
                                    ui::badge(trf("Agent: {0}", &[&a.as_str()]), ui.accent)
                                }),
                            )
                            .when(report.tainted_by_foreign_text, |row| {
                                row.child(ui::badge(tr("Foreign text"), ui.warning))
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.foreground)
                            .child(localized_run_summary(&report.summary)),
                    )
                    .children(report.pause_reason.as_ref().map(|reason| {
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.warning)
                            .child(pause_reason_label(reason))
                    }))
                    .children(draft_preview.map(|draft| {
                        div()
                            .p_2()
                            .rounded(px(RADIUS_XS))
                            .bg(ui.island)
                            .border_1()
                            .border_color(ui.divider)
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.foreground)
                            .child(draft)
                    }))
            }))
    }
}

fn insp_section(ui: UiColors) -> gpui::Div {
    div()
        .p_3()
        .border_b_1()
        .border_color(ui.divider)
        .flex()
        .flex_col()
        .gap_2()
}

fn insp_field(label: &'static str, input: Entity<TextInput>, ui: UiColors) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(label),
        )
        .child(div().w_full().flex().flex_col().child(input))
}

fn readonly_kv(label: &'static str, value: &str, ui: UiColors) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .text_size(px(theme::TEXT_XS))
        .child(div().text_color(ui.text_muted).child(label))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_right()
                .font_family(theme::code_font())
                .text_color(ui.foreground)
                .child(value.to_string()),
        )
}

fn json_box(json: &str, ui: UiColors) -> impl IntoElement {
    div()
        .p_2p5()
        .rounded(px(RADIUS_SM))
        .bg(ui.input_background)
        .border_1()
        .border_color(ui.divider)
        .font_family(theme::code_font())
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(ui.foreground)
        .child(json.to_string())
}

/// What an agent offers a block: its models (the account default alias left out — «As in
/// settings» stands for it) and efforts, as its last check listed them (`agent-probe-cache.json`);
/// the factory's own efforts when the check listed none.
#[derive(Clone, Default)]
pub(super) struct AgentChoices {
    models: Vec<ModelOption>,
    efforts: Vec<EffortOption>,
}

impl AgentChoices {
    fn of(agent_id: &str, cx: &App) -> Self {
        let path = crate::base::settings::agent_config(agent_id, cx).path;
        let state = crate::agents::cached_agent_state(agent_id, path.as_deref());
        let models = state
            .as_ref()
            .map(|state| {
                state
                    .models
                    .iter()
                    .filter(|model| !model.disabled && model.id != "default")
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let mut efforts = state.map(|state| state.efforts).unwrap_or_default();
        if efforts.is_empty()
            && let Some(factory) = crate::base::agent_registry::factory(agent_id, cx)
        {
            efforts = factory.default_efforts();
        }
        Self { models, efforts }
    }
}

fn chip_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded(px(RADIUS_SM))
        .border_1()
        .text_size(px(theme::TEXT_XS))
        .cursor_pointer()
        .when(active, |el| {
            el.border_color(UiColors::tint(ui.accent, 0.50))
                .bg(ui.accent_soft)
                .text_color(ui.accent_text)
                .font_weight(FontWeight::MEDIUM)
        })
        .when(!active, |el| {
            el.border_color(ui.input_border)
                .bg(ui.input_background)
                .text_color(ui.text_muted)
                .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
        })
        .child(label.into())
}

/// Extracts top-level template placeholders (`{{prefix.key}}`) from a JSON object for clickable
/// insertion chips in the Inspector's "Data" tab.
fn extract_template_vars(prefix: &str, value: &Value) -> Vec<String> {
    let Some(obj) = value.as_object() else {
        return Vec::new();
    };
    obj.keys()
        .take(10)
        .map(|k| format!("{{{{{prefix}.{k}}}}}"))
        .collect()
}

/// Caps displayed step JSON so huge tool outputs never stall Inspector renders.
fn truncate_json_display(pretty: &str) -> String {
    const MAX_BYTES: usize = 16_384;
    if pretty.len() <= MAX_BYTES {
        return pretty.to_string();
    }
    let mut end = MAX_BYTES;
    while end > 0 && !pretty.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n…", &pretty[..end])
}

fn flow_template_vars(flow: &Flow) -> &'static [&'static str] {
    let is_tracker = flow
        .nodes
        .iter()
        .any(|n| matches!(&n.kind, NodeKind::Trigger(cfg) if cfg.plugin_id == "flux.yandex"));
    if is_tracker {
        &[
            "{{trigger.key}}",
            "{{trigger.summary}}",
            "{{trigger.author}}",
            "{{trigger.comment_text}}",
            "{{last.text}}",
            "{{approved.text}}",
        ]
    } else {
        &[
            "{{trigger.chat}}",
            "{{trigger.chat_title}}",
            "{{trigger.sender}}",
            "{{trigger.text}}",
            "{{last.text}}",
            "{{approved.text}}",
        ]
    }
}

fn flow_field_hints(flow: &Flow) -> &'static [&'static str] {
    let is_tracker = flow
        .nodes
        .iter()
        .any(|n| matches!(&n.kind, NodeKind::Trigger(cfg) if cfg.plugin_id == "flux.yandex"));
    if is_tracker {
        &[
            "trigger.queue",
            "trigger.status",
            "trigger.author",
            "trigger.comment_text",
        ]
    } else {
        &[
            "trigger.text",
            "trigger.chat_title",
            "trigger.sender",
            "trigger.chat_kind",
        ]
    }
}

fn render_copyable_var_chips(
    prefix: &'static str,
    vars: &'static [&'static str],
    ui: UiColors,
    cx: &mut Context<FlowsView>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_wrap()
        .gap_1()
        .children(vars.iter().enumerate().map(|(i, &var)| {
            div()
                .id((prefix, i))
                .px_1p5()
                .py(px(2.))
                .rounded(px(RADIUS_XS))
                .bg(ui.accent_soft)
                .border_1()
                .border_color(UiColors::tint(ui.accent, 0.30))
                .font_family(theme::code_font())
                .text_size(px(10.5))
                .text_color(ui.accent_text)
                .cursor_pointer()
                .hover(move |s| s.bg(ui.accent).text_color(ui.on_accent))
                .tooltip(ui::tooltip(tr("Copy variable"), None))
                .child(var)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(var.to_string()));
                }))
        }))
}

fn render_param_field(
    id: (&'static str, usize),
    param: &super::editor::ParamEditorField,
    ui: UiColors,
    on_focus_click: impl Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let label = if param.required {
        format!("{} *", param.name)
    } else {
        param.name.clone()
    };
    let desc = if param.description.chars().count() > 110 {
        let mut s: String = param.description.chars().take(109).collect();
        s.push('…');
        s
    } else {
        param.description.clone()
    };
    div()
        .id(id)
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .on_mouse_down(gpui::MouseButton::Left, on_focus_click)
        .child(
            div().flex().items_center().justify_between().gap_1().child(
                div()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_XS))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.foreground)
                    .child(label),
            ),
        )
        .child(div().w_full().flex().flex_col().child(param.input.clone()))
        .when(!desc.is_empty(), |col| {
            col.child(div().text_size(px(10.5)).text_color(ui.dim).child(desc))
        })
}
