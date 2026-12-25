use flux_agent::EffortOption;
use flux_flow::{AgentSelection, Flow, FlowScope, SandboxProfile};
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, FontWeight, div, px};

use crate::models::router_upstream;
use crate::ui::editor::{FlowsView, port_label};
use crate::ui::inspector::{
    AgentChoices, flow_template_vars, insp_area, insp_field, insp_group, insp_hint, insp_input_row,
    insp_options, insp_pair, insp_section, insp_title, insp_toggle, insp_vars, readonly_kv,
};
use flux_base::agent_registry;
use flux_base::components::{self as ui, NoticeKind};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// The branches offered by a click: the names, the default one and what they are for.
const BRANCH_PRESETS: [(&[&str], &str, &str); 2] = [
    (&["reply", "ignore"], "ignore", "reply / ignore"),
    (&["answer", "fix"], "answer", "answer / fix"),
];

impl FlowsView {
    pub(super) fn render_agent_inspector(
        &self,
        flow: &Flow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .child(self.agent_sandbox_section(flow, ui, cx))
            .child(self.agent_prompt_section(flow, ui, cx))
            .child(self.agent_bounds_section(flow, ui, cx))
            .child(self.agent_branches_section(ui, cx))
    }

    /// Who works, with which model and what it may touch.
    fn agent_sandbox_section(&self, flow: &Flow, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let chosen = match &self.form_agent_selection {
            AgentSelection::Specific { agent_id } => Some(agent_id.clone()),
            AgentSelection::FromRouter => None,
        };
        let agents = std::iter::once((None, tr("Auto").to_string()))
            .chain(
                agent_registry::all_factories(cx)
                    .into_iter()
                    .filter(|factory| !flow.private || factory.supports_private_sessions())
                    .map(|factory| {
                        let about = factory.descriptor();
                        (Some(about.id.as_str().to_string()), about.name.clone())
                    }),
            )
            .map(|(id, name)| {
                let active = id == chosen;
                (id, name, active)
            })
            .collect::<Vec<_>>();
        let sandboxes = [
            (SandboxProfile::ReadOnly, tr("Read-only")),
            (SandboxProfile::Plan, tr("Plan")),
            (SandboxProfile::WorktreeCode, tr("Worktree + code")),
        ]
        .map(|(profile, name)| (profile, name.to_string(), self.form_sandbox == profile));
        insp_section(tr("Agent and sandbox"), ui)
            .child(insp_options(
                "insp-agent",
                None,
                agents,
                ui,
                cx,
                |this, agent, _| {
                    let selection = match agent {
                        Some(agent_id) => AgentSelection::Specific {
                            agent_id: agent_id.clone(),
                        },
                        None => AgentSelection::FromRouter,
                    };
                    if this.form_agent_selection != selection {
                        this.form_model = None;
                        this.form_effort = None;
                    }
                    this.form_agent_selection = selection;
                },
            ))
            .child(self.render_model_effort(flow, ui, cx))
            .child(insp_options(
                "insp-sandbox",
                Some(tr("Permissions")),
                sandboxes,
                ui,
                cx,
                |this, profile, _| this.form_sandbox = *profile,
            ))
            .when(
                self.form_sandbox == SandboxProfile::WorktreeCode,
                |section| section.child(self.worktree_options(ui, cx)),
            )
    }

    fn worktree_options(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(insp_hint(
                tr(
                    "Edits files strictly inside an isolated git worktree (place a Git worktree block before this node). External text always blocks autonomous git push.",
                ),
                ui,
            ))
            .child(insp_toggle(
                "insp-allow-git-push",
                tr("Allow git push"),
                Some(tr("Only to unprotected branches")),
                self.form_allow_git_push,
                ui,
                cx,
                |this, on| this.form_allow_git_push = on,
            ))
            .child(insp_field(
                tr("Protected branches (comma-separated)"),
                self.agent_protected_branches_input.clone(),
                ui,
            ))
    }

    /// The block's model and effort: «As in settings» first, then what the agent's last check
    /// listed; with the router choosing the agent, a class of models.
    fn render_model_effort(&self, flow: &Flow, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let AgentSelection::Specific { agent_id } = &self.form_agent_selection else {
            return self.render_router_model_effort(ui, cx).into_any_element();
        };
        // A saved choice can become unavailable when the flow gains a private binding.
        // Keep it intact, but do not suggest its models or claim the step will run.
        if flow.private
            && let Some(factory) = agent_registry::factory(agent_id, cx)
            && !factory.supports_private_sessions()
        {
            return ui::notice(
                NoticeKind::Warning,
                trf(
                    "{0} isn't available for hidden chats yet — choose another agent.",
                    &[&factory.descriptor().name],
                ),
                ui,
            )
            .into_any_element();
        }
        // A pinned agent after a router: the router's choice doesn't reach this block.
        let pinned = self
            .selected_node
            .as_ref()
            .is_some_and(|node| router_upstream(flow, node))
            .then(|| {
                let name = agent_registry::display_name(agent_id, cx);
                ui::notice(
                    NoticeKind::Warning,
                    trf(
                        "The router above doesn't choose this step's agent: it always runs on {0}.",
                        &[&name],
                    ),
                    ui,
                )
            });
        let choices = self.agent_choices_for(agent_id, cx);
        let efforts = choices.efforts_of(self.form_model.as_deref());
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .children(pinned)
            .child(self.model_options(choices, ui, cx))
            .when(!efforts.is_empty(), |column| {
                column.child(self.effort_options(&efforts, ui, cx))
            })
            .into_any_element()
    }

    fn model_options(&self, choices: AgentChoices, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let models = std::iter::once((None, tr("As in settings").to_string()))
            .chain(
                choices
                    .models
                    .iter()
                    .map(|model| (Some(model.id.clone()), model.display_name.clone())),
            )
            .map(|(id, name)| {
                let active = self.form_model == id;
                (id, name, active)
            })
            .collect::<Vec<_>>();
        insp_options(
            "insp-model",
            Some(tr("Model")),
            models,
            ui,
            cx,
            move |this, model, _| {
                this.form_model = model.clone();
                // An effort the model doesn't have goes back to the settings'.
                let known = choices.efforts_of(model.as_deref());
                if !this
                    .form_effort
                    .as_ref()
                    .is_some_and(|effort| known.iter().any(|option| &option.id == effort))
                {
                    this.form_effort = None;
                }
            },
        )
    }

    fn effort_options(
        &self,
        efforts: &[EffortOption],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let items = std::iter::once((None, tr("As in settings").to_string()))
            .chain(efforts.iter().map(|effort| {
                (
                    Some(effort.id.clone()),
                    flux_agents::composer::effort_short(&effort.id, efforts),
                )
            }))
            .map(|(id, name)| {
                let active = self.form_effort == id;
                (id, name, active)
            })
            .collect::<Vec<_>>();
        insp_options(
            "insp-effort",
            Some(tr("Effort")),
            items,
            ui,
            cx,
            |this, effort, _| {
                this.form_effort = effort.clone();
            },
        )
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

    fn max_turns(&self, cx: &App) -> u32 {
        let text = self.agent_max_turns_input.read(cx).text();
        text.trim().parse::<u32>().unwrap_or(6)
    }

    fn agent_prompt_section(&self, flow: &Flow, ui: UiColors, cx: &mut Context<Self>) -> Div {
        insp_group(ui)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(insp_title(tr("Agent prompt")))
                    .child(insp_hint(
                        trf("≤ {0} turns", &[&self.max_turns(cx).to_string()]),
                        ui,
                    )),
            )
            .child(insp_area(&self.prompt_input, 96., ui, cx))
            .child(insp_vars(
                "insert-var",
                flow_template_vars(flow).iter().map(|var| var.to_string()),
                tr("Insert variable into prompt"),
                ui,
                cx,
                |this, var, cx| {
                    this.prompt_input
                        .update(cx, |input, cx| input.insert(var, cx))
                },
            ))
    }

    fn agent_bounds_section(&self, flow: &Flow, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let turns = self.max_turns(cx);
        let presets = [(1u32, tr("1 (router)")), (4, "4"), (8, "8"), (12, "12")]
            .map(|(value, name)| (value, name.to_string(), turns == value));
        let scope = match &flow.scope {
            FlowScope::Global => tr("Global").to_string(),
            FlowScope::Project { project_id, .. } => project_id.clone(),
            FlowScope::ProjectGroup { group_id } => group_id.clone(),
        };
        insp_section(tr("Limits of a step"), ui)
            .child(insp_pair(
                insp_field(tr("Max turns"), self.agent_max_turns_input.clone(), ui),
                insp_field(tr("Timeout (sec)"), self.agent_timeout_input.clone(), ui),
            ))
            .child(insp_options(
                "insp-turns-preset",
                None,
                presets,
                ui,
                cx,
                |this, turns, cx| {
                    let text = turns.to_string();
                    this.agent_max_turns_input
                        .update(cx, |input, cx| input.set_text(&text, cx));
                    if *turns == 1 {
                        this.form_reuse_session = false;
                    }
                },
            ))
            .child(insp_toggle(
                "insp-reuse-session",
                tr("Reuse session per chat or task"),
                None,
                self.form_reuse_session,
                ui,
                cx,
                |this, on| this.form_reuse_session = on,
            ))
            .child(readonly_kv(tr("Scope"), &scope, ui))
    }

    /// The outputs of a block that chooses the way: their names, the default one.
    fn agent_branches_section(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let branches: Vec<AnyElement> = (0..self.form_branches.len())
            .map(|index| self.branch_chip(index, ui, cx))
            .collect();
        let mut presets: Vec<(Option<usize>, String, bool)> = BRANCH_PRESETS
            .iter()
            .enumerate()
            .map(|(index, (_, _, name))| (Some(index), tr(name).to_string(), false))
            .collect();
        if !branches.is_empty() {
            presets.push((None, tr("Clear").to_string(), false));
        }
        insp_section(tr("Routing branches"), ui)
            .child(insp_hint(
                tr(
                    "Leave empty for a single “finished” output, or add branches to turn this block into an AI router.",
                ),
                ui,
            ))
            .when(!branches.is_empty(), |section| {
                section.child(div().flex().flex_wrap().gap(px(5.)).children(branches))
            })
            .child(insp_input_row(
                self.branch_add_input.clone(),
                ui::text_button("insp-add-branch", tr("Add"), false, ui).on_click(cx.listener(
                    |this, _, _, cx| {
                        let name = this.branch_add_input.read(cx).text();
                        this.add_agent_branch(&name, cx);
                    },
                )),
            ))
            .child(insp_options("branch-preset", None, presets, ui, cx, |this, preset, _| {
                let (branches, default) = match preset {
                    Some(index) => {
                        let (branches, default, _) = BRANCH_PRESETS[*index];
                        (branches, default)
                    }
                    None => (&[] as &[&str], "done"),
                };
                this.form_branches = branches.iter().map(|name| name.to_string()).collect();
                this.form_default_port = default.to_string();
            }))
    }

    /// A branch: a click makes it the default one, the cross removes it.
    fn branch_chip(&self, index: usize, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let name = self.form_branches[index].clone();
        let default = self.form_default_port == name;
        let label = if default {
            format!("{} · {}", port_label(&name), tr("default"))
        } else {
            port_label(&name)
        };
        let (set_name, remove_name) = (name.clone(), name);
        div()
            .h(px(26.))
            .pl(px(9.))
            .pr(px(5.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(7.))
            .border_1()
            .border_color(if default {
                UiColors::tint(ui.accent, 0.55)
            } else {
                ui.input_border
            })
            .when(default, |chip| {
                chip.bg(ui.accent_soft)
                    .text_color(ui.accent_text)
                    .font_weight(FontWeight::MEDIUM)
            })
            .text_size(px(theme::TEXT_SM))
            .child(
                div()
                    .id(("branch-set-default", index))
                    .cursor_pointer()
                    .tooltip(ui::tooltip(tr("Set as default branch"), None))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.form_default_port = set_name.clone();
                        this.on_form_edited(cx);
                    })),
            )
            .child(
                div()
                    .id(("branch-remove", index))
                    .p(px(3.))
                    .rounded(px(ui::RADIUS_XS))
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.pressed))
                    .tooltip(ui::tooltip(tr("Remove branch"), None))
                    .child(icon(IconName::Close, ui.text_muted).size(px(10.)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.remove_agent_branch(&remove_name, cx)
                    })),
            )
            .into_any_element()
    }
}
