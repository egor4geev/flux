//! Right floating/docked Inspector for Automations (ADR-045, Part 3a).
//!
//! Displays either:
//! - Selected node inspector with two tabs: **Settings** (per-node parameters, clickable
//!   `{{variable}}` insertion chips, and the "With approval ↔ Full autonomy" trust toggle gated by
//!   the safety confirmation dialog) and **Data** (real in-memory Input/Output JSON from the
//!   highlighted run or last Dry Run).
//! - Flow settings panel (flow name, scope, inline Dry Run sample input + report, Delete flow).

use flux_flow::{
    AgentSelection, ApprovalMode, DryRunReport, Flow, FlowScope, Node, NodeKind, RunStatus,
    SandboxProfile, StepIoRecord,
};
use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, FontWeight, IntoElement, SharedString, div,
    prelude::*, px,
};
use serde_json::Value;

use super::canvas_view::{node_accent_color, node_icon_name, node_source_label};
use super::overlays::overlay_panel;
use super::{
    FlowsView, InspectorTab, OverlayMetrics, PausePolicyChoice, ResolvedTrace, format_duration_ms,
    plugin_short_name, port_label, run_status_label, trigger_label,
};
use crate::flow_service::pause_reason_label;
use crate::flow_templates::trigger_choices_for_plugin;
use crate::i18n::{tr, trf};
use crate::icons::{IconName, icon};
use crate::input::TextInput;
use crate::motion;
use crate::settings::UiStyle;
use crate::theme::{self, UiColors};
use crate::ui::{self, RADIUS_MD, RADIUS_SM, RADIUS_XS};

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
                        this.inspector_open = false;
                        this.selected_node = None;
                        cx.notify();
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
                        .child(ui::badge(node_source_label(&node.kind), ui.text_muted)),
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

        match &node.kind {
            NodeKind::Trigger(_) => body.child(self.render_trigger_inspector(ui, cx)),
            NodeKind::Guard(_) => body.child(self.render_guard_inspector(ui)),
            NodeKind::QuotaRouter(_) => body.child(self.render_quota_inspector(ui, cx)),
            NodeKind::Agent(cfg) => body.child(self.render_agent_inspector(flow, cfg, ui, cx)),
            NodeKind::Approval(cfg) => body
                .child(self.render_approval_trust_section(autonomy_valid, ui, cx))
                .child(
                    insp_section(ui)
                        .child(ui::section_label(tr("Templates"), ui))
                        .child(readonly_kv(tr("Channel"), &cfg.channel_template, ui))
                        .child(readonly_kv(tr("Target"), &cfg.target_template, ui))
                        .child(readonly_kv(tr("Draft"), &cfg.body_template, ui)),
                ),
            NodeKind::PluginAction(cfg) => {
                let args_pretty = serde_json::to_string_pretty(&cfg.arguments_template)
                    .unwrap_or_else(|_| "{}".to_string());
                body.when(cfg.write, |b| {
                    b.child(self.render_approval_trust_section(autonomy_valid, ui, cx))
                })
                .child(
                    insp_section(ui)
                        .child(ui::section_label(tr("Action"), ui))
                        .child(readonly_kv(
                            tr("Plugin"),
                            plugin_short_name(&cfg.plugin_id),
                            ui,
                        ))
                        .child(readonly_kv(tr("Tool"), &cfg.tool_name, ui))
                        .child(
                            div()
                                .p_2()
                                .rounded(px(RADIUS_SM))
                                .bg(ui.input_background)
                                .border_1()
                                .border_color(ui.divider)
                                .font_family(theme::code_font())
                                .text_size(px(11.))
                                .text_color(ui.text_muted)
                                .child(args_pretty),
                        ),
                )
            }
            NodeKind::FluxOp(op) => {
                let summary = match op {
                    flux_flow::FluxOpConfig::ProjectCheck {
                        command,
                        timeout_secs,
                    } => format!("{command} ({timeout_secs}s)"),
                    flux_flow::FluxOpConfig::GitWorktree {
                        branch_template,
                        cleanup_on_finish,
                    } => format!("{branch_template} (cleanup: {cleanup_on_finish})"),
                    flux_flow::FluxOpConfig::Notify {
                        title_template,
                        body_template,
                        ..
                    } => format!("{title_template}: {body_template}"),
                    flux_flow::FluxOpConfig::RouteProjectGroup => tr("Project routing").to_string(),
                };
                body.child(
                    insp_section(ui)
                        .child(ui::section_label(tr("Operation"), ui))
                        .child(
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.foreground)
                                .child(summary),
                        ),
                )
            }
        }
    }

    fn render_trigger_inspector(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
        let choices = trigger_choices_for_plugin(&self.form_trigger_plugin);
        let filter_self = self.form_filter_self;

        insp_section(ui)
            .child(ui::section_label(tr("Trigger"), ui))
            .when(!choices.is_empty(), |sec| {
                sec.child(div().flex().flex_wrap().gap_1p5().children(
                    choices.iter().enumerate().map(|(idx, &(id, _))| {
                        let active = self.form_trigger_id == id;
                        chip_button(("insp-trigger", idx), trigger_label(id), active, ui).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.form_trigger_id = id.to_string();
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
                        ui::switch("insp-filter-self", filter_self, ui).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.form_filter_self = !filter_self;
                                this.on_form_edited(cx);
                            },
                        )),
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
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.form_pause_policy = choice;
                                        this.on_form_edited(cx);
                                    },
                                ))
                            }),
                        ),
                    ),
            )
    }

    fn render_guard_inspector(&self, ui: UiColors) -> impl IntoElement {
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
            .child(insp_field(
                tr("Only these chats or tasks (optional)"),
                self.allow_targets_input.clone(),
                ui,
            ))
    }

    fn render_quota_inspector(&self, ui: UiColors, cx: &mut Context<Self>) -> impl IntoElement {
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
                            let label = crate::agent_registry::descriptor(&cand.agent_id, cx)
                                .map(|d| d.name)
                                .unwrap_or_else(|| cand.agent_id.clone());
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
                                        .child(format!("{}. {label}", index + 1)),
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
    }

    fn render_agent_inspector(
        &self,
        flow: &Flow,
        cfg: &flux_flow::AgentNodeConfig,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let placeholders: &[&str] = if self.form_trigger_plugin == "flux.yandex" {
            &[
                "{{trigger.key}}",
                "{{trigger.summary}}",
                "{{trigger.author}}",
                "{{trigger.comment_text}}",
            ]
        } else {
            &[
                "{{trigger.chat_title}}",
                "{{trigger.sender}}",
                "{{trigger.text}}",
            ]
        };
        let scope_label = cfg
            .project_override
            .clone()
            .unwrap_or_else(|| match &flow.scope {
                FlowScope::Global => tr("Global").to_string(),
                FlowScope::Project { project_id, .. } => project_id.clone(),
                FlowScope::ProjectGroup { group_id } => group_id.clone(),
            });
        let cur_agent = &self.form_agent_selection;
        let cur_sandbox = self.form_sandbox;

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
                                    this.on_form_edited(cx);
                                })),
                            )
                            .children(
                                crate::agent_registry::all_factories(cx)
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, factory)| {
                                        let desc = factory.descriptor();
                                        let aid = desc.id.as_str().to_string();
                                        let active = matches!(
                                            cur_agent,
                                            AgentSelection::Specific { agent_id } if agent_id == &aid
                                        );
                                        let short = match aid.as_str() {
                                            "claude" => "Claude".to_string(),
                                            "gemini" => "Gemini".to_string(),
                                            _ => desc.name.clone(),
                                        };
                                        chip_button(("insp-agent-spec", i), short, active, ui)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.form_agent_selection =
                                                    AgentSelection::Specific {
                                                        agent_id: aid.clone(),
                                                    };
                                                this.on_form_edited(cx);
                                            }))
                                    }),
                            ),
                    )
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
                            ),
                    )
                    .child(readonly_kv(tr("Scope"), &scope_label, ui)),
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
                                trf("≤ {0} turns", &[&cfg.max_turns.to_string()]),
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

    fn render_approval_trust_section(
        &self,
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
                                            .child(if require_approval {
                                                tr("Drafts pause in the Pulse and remote bot until you click Send or Reject.")
                                            } else {
                                                tr("Replies go directly to the triggering chat or task without a confirmation card.")
                                            }),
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

        let Some(record) = step_io else {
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
                            .map(|p| ui::badge(port_label(p), ui.success)),
                    )
                    .children(
                        record
                            .error
                            .as_ref()
                            .map(|_| ui::badge(tr("Failed"), ui.error)),
                    ),
            ),
        )
        .children(record.error.as_ref().map(|err| {
            insp_section(ui).child(
                div()
                    .p_2()
                    .rounded(px(RADIUS_SM))
                    .bg(UiColors::tint(ui.error, 0.12))
                    .border_1()
                    .border_color(UiColors::tint(ui.error, 0.36))
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.error)
                    .child(err.clone()),
            )
        }))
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
        let scope_label = match &flow.scope {
            FlowScope::Global => tr("Global").to_string(),
            FlowScope::Project { project_id, .. } => project_id.clone(),
            FlowScope::ProjectGroup { group_id } => group_id.clone(),
        };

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
                .child(readonly_kv(tr("Scope"), &scope_label, ui)),
        )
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
                            .child(report.summary.clone()),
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
