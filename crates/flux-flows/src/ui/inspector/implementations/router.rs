use flux_base::agent_registry;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, div, px};

use crate::models::{MODEL_FAST, MODEL_STRONG};
use crate::ui::editor::FlowsView;
use crate::ui::inspector::{insp_field, insp_hint, insp_options, insp_section, insp_toggle};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, agent_brand_icon};
use flux_base::theme::{self, UiColors};

impl FlowsView {
    pub(super) fn render_quota_inspector(
        &self,
        private: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let reserve = self
            .reserve_5h_input
            .read(cx)
            .text()
            .trim()
            .parse::<u8>()
            .unwrap_or(25)
            .min(95);
        div()
            .child(self.agent_order_section(private, ui, cx))
            .child(
                insp_section(tr("Limits and country"), ui)
                    .child(insp_field(
                        tr("Keep 5h quota reserve (%)"),
                        self.reserve_5h_input.clone(),
                        ui,
                    ))
                    .child(insp_hint(
                        trf(
                            "Automation stops at {0}% of the 5h window, reserving {1}% for manual work.",
                            &[&(100 - reserve).to_string(), &reserve.to_string()],
                        ),
                        ui,
                    )),
            )
            .child(insp_section(tr("Power"), ui).child(insp_toggle(
                "insp-keep-awake",
                tr("Keep computer awake while running"),
                None,
                self.form_keep_awake,
                ui,
                cx,
                |this, on| this.form_keep_awake = on,
            )))
    }

    /// The agents in the order they are tried, and the ones to add.
    fn agent_order_section(&self, private: bool, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let rows: Vec<AnyElement> = (0..self.form_agents.len())
            .map(|index| self.agent_order_row(index, private, ui, cx))
            .collect();
        let more: Vec<(String, String, bool)> = agent_registry::enabled_factories(cx)
            .into_iter()
            .filter(|factory| !private || factory.supports_private_sessions())
            .map(|factory| factory.descriptor().clone())
            .filter(|about| {
                !self
                    .form_agents
                    .iter()
                    .any(|candidate| candidate.agent_id == about.id.as_str())
            })
            .map(|about| {
                (
                    about.id.as_str().to_string(),
                    format!("+ {}", about.name),
                    false,
                )
            })
            .collect();
        insp_section(tr("Agent priority order"), ui)
            .when(!rows.is_empty(), |section| {
                section.child(div().flex().flex_col().gap(px(3.)).children(rows))
            })
            .when(!more.is_empty(), |section| {
                section.child(insp_options(
                    "insp-add-cand",
                    None,
                    more,
                    ui,
                    cx,
                    |this, id, _| {
                        this.form_agents.push(flux_flow::AgentCandidate {
                            agent_id: id.clone(),
                            reserve_5h_pct: 20,
                            reserve_7d_pct: None,
                        });
                    },
                ))
            })
    }

    fn agent_order_row(
        &self,
        index: usize,
        private: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = &self.form_agents[index].agent_id;
        let factory = agent_registry::factory(id, cx);
        let skipped = private
            && factory
                .as_ref()
                .is_some_and(|factory| !factory.supports_private_sessions());
        let name = factory
            .as_ref()
            .map_or_else(|| id.clone(), |factory| factory.descriptor().name.clone());
        div()
            .h(px(32.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(ui::RADIUS_SM))
            .border_1()
            .border_color(ui.input_border)
            .text_size(px(theme::TEXT_SM + 0.5))
            .child(
                div()
                    .flex_none()
                    .text_color(ui.text_muted)
                    .child((index + 1).to_string()),
            )
            .children(factory.map(|factory| agent_brand_icon(factory.descriptor(), 14., ui)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(skipped, |row| row.text_color(ui.dim))
                    .child(if skipped {
                        trf("{0} is skipped for hidden chats", &[&name])
                    } else {
                        name
                    }),
            )
            .when(index > 0, |row| {
                row.child(
                    ui::icon_button(("insp-agent-up", index), IconName::ArrowUp, ui)
                        .size(px(24.))
                        .tooltip(ui::tooltip(tr("Try earlier"), None))
                        .on_click(cx.listener(move |this, _, _, cx| this.move_agent_up(index, cx))),
                )
            })
            .into_any_element()
    }

    /// The block's model and effort with the router choosing the agent: a class of its models
    /// («Fast», «Strong») and an effort every agent has.
    pub(super) fn render_router_model_effort(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let models = [
            (None, tr("As in settings")),
            (Some(MODEL_FAST), tr("Fast")),
            (Some(MODEL_STRONG), tr("Strong")),
        ]
        .map(|(value, name)| {
            let value = value.map(str::to_string);
            let active = self.form_model == value;
            (value, name.to_string(), active)
        });
        let efforts = [None, Some("low"), Some("medium"), Some("high")].map(|value| {
            let name = value.map_or_else(
                || tr("As in settings").to_string(),
                |id| flux_agents::composer::effort_short(id, &[]),
            );
            let value = value.map(str::to_string);
            let active = self.form_effort == value;
            (value, name, active)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(insp_options(
                "insp-model",
                Some(tr("Model")),
                models,
                ui,
                cx,
                |this, model, _| {
                    this.form_model = model.clone();
                },
            ))
            .child(insp_options(
                "insp-effort",
                Some(tr("Effort")),
                efforts,
                ui,
                cx,
                |this, effort, _| this.form_effort = effort.clone(),
            ))
    }
}
