use flux_flow::{FlowScope, ProjectGroup};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, div, px};

use crate::ui::editor::FlowsView;
use crate::ui::inspector::{
    chip_button, insp_field, insp_input_row, insp_label, insp_options, insp_pair, insp_section,
};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::theme::{self, UiColors};

impl FlowsView {
    /// The groups of projects: which one the flow works on, its repositories and the rules that
    /// choose among them.
    pub(super) fn render_project_groups_section(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let groups = self.project_groups(cx);
        let chosen = match &self.form_scope {
            FlowScope::ProjectGroup { group_id } => {
                groups.iter().find(|group| &group.id == group_id).cloned()
            }
            _ => None,
        };
        let items = groups
            .iter()
            .map(|group| {
                let active = chosen.as_ref().is_some_and(|chosen| chosen.id == group.id);
                (group.id.clone(), group.name.clone(), active)
            })
            .collect::<Vec<_>>();
        insp_section(tr("Project groups"), ui)
            .when(!items.is_empty(), |section| {
                section.child(insp_options(
                    "pg-select",
                    None,
                    items,
                    ui,
                    cx,
                    |this, id, _| {
                        this.form_scope = FlowScope::ProjectGroup {
                            group_id: id.clone(),
                        };
                    },
                ))
            })
            .child(insp_input_row(
                self.group_name_input.clone(),
                ui::text_button("pg-create", tr("Create"), false, ui).on_click(cx.listener(
                    |this, _, _, cx| {
                        let name = this.group_name_input.read(cx).text();
                        this.create_project_group(&name, cx);
                    },
                )),
            ))
            .children(chosen.map(|group| {
                div()
                    .p(px(9.))
                    .rounded(px(ui::RADIUS_SM))
                    .border_1()
                    .border_color(ui.input_border)
                    .flex()
                    .flex_col()
                    .gap(px(9.))
                    .child(self.group_projects(&group, ui, cx))
                    .child(self.group_rules(&group, ui, cx))
            }))
    }

    fn group_projects(&self, group: &ProjectGroup, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let (delete_id, add_id) = (group.id.clone(), group.id.clone());
        let rows: Vec<AnyElement> = (0..group.projects.len())
            .map(|index| self.group_project_row(group, index, ui, cx))
            .collect();
        let here = self
            .project_root
            .clone()
            .filter(|root| !group.projects.iter().any(|project| &project.path == root))
            .map(|root| (group.id.clone(), root.display().to_string()));
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(insp_label(
                        trf("Repositories ({0})", &[&group.projects.len().to_string()]),
                        ui,
                    ))
                    .child(
                        ui::icon_button("pg-delete", IconName::Trash, ui)
                            .size(px(24.))
                            .tooltip(ui::tooltip(tr("Delete group"), None))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.delete_project_group(&delete_id, cx)
                            })),
                    ),
            )
            .children(rows)
            .children(here.map(|(id, path)| {
                div().flex().child(
                    chip_button(
                        "pg-add-current-proj",
                        tr("+ Add current project"),
                        false,
                        ui,
                    )
                    .on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.add_project_to_group(&id, &path, cx)
                        }),
                    ),
                )
            }))
            .child(insp_input_row(
                self.group_project_path_input.clone(),
                ui::text_button("pg-add-proj", tr("Add"), false, ui).on_click(cx.listener(
                    move |this, _, _, cx| {
                        let path = this.group_project_path_input.read(cx).text();
                        this.add_project_to_group(&add_id, &path, cx);
                    },
                )),
            ))
    }

    /// A repository of the group: a click makes it the one for events no rule takes.
    fn group_project_row(
        &self,
        group: &ProjectGroup,
        index: usize,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let project = &group.projects[index];
        let default = group.default_project.as_deref() == Some(project.id.as_str());
        let name = if default {
            format!("{} · {}", project.name, tr("default"))
        } else {
            project.name.clone()
        };
        let (group_id, project_id) = (group.id.clone(), project.id.clone());
        let (remove_group, remove_project) = (group_id.clone(), project_id.clone());
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .id(("pg-proj-def", index))
                    .flex_1()
                    .min_w_0()
                    .px(px(6.))
                    .py(px(3.))
                    .rounded(px(ui::RADIUS_XS))
                    .cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .tooltip(ui::tooltip(tr("Set as default project"), None))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::TEXT_SM + 0.5))
                            .when(default, |name| {
                                name.font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.accent_text)
                            })
                            .child(name),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(project.path.display().to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_group_default_project(&group_id, &project_id, cx)
                    })),
            )
            .child(
                ui::icon_button(("pg-proj-rm", index), IconName::Close, ui)
                    .size(px(24.))
                    .tooltip(ui::tooltip(tr("Remove from the group"), None))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.remove_project_from_group(&remove_group, &remove_project, cx)
                    })),
            )
            .into_any_element()
    }

    /// «queue = PRISM → prism»: which repository an event goes to.
    fn group_rules(&self, group: &ProjectGroup, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let rules: Vec<AnyElement> = (0..group.rules.len())
            .map(|index| self.group_rule_row(group, index, ui, cx))
            .collect();
        let column = div()
            .pt(px(9.))
            .border_t_1()
            .border_color(ui.divider)
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(insp_label(tr("Routing rules"), ui))
            .children(rules);
        if group.projects.is_empty() {
            return column;
        }
        let target = self
            .group_rule_target_project
            .clone()
            .filter(|id| group.projects.iter().any(|project| &project.id == id))
            .or_else(|| group.projects.first().map(|project| project.id.clone()));
        let chips: Vec<_> = group
            .projects
            .iter()
            .enumerate()
            .map(|(index, project)| {
                let id = project.id.clone();
                let active = target.as_deref() == Some(project.id.as_str());
                chip_button(("pg-rule-proj", index), project.name.clone(), active, ui).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.group_rule_target_project = Some(id.clone());
                        cx.notify();
                    }),
                )
            })
            .collect();
        let group_id = group.id.clone();
        column
            .child(insp_pair(
                insp_field(tr("Field"), self.group_rule_field_input.clone(), ui),
                insp_field(tr("Equals"), self.group_rule_equals_input.clone(), ui),
            ))
            .child(div().flex().flex_wrap().gap(px(5.)).children(chips))
            .child(div().flex().child(
                ui::text_button("pg-add-rule", tr("Add rule"), false, ui).on_click(
                    cx.listener(move |this, _, _, cx| this.add_rule_to_group(&group_id, cx)),
                ),
            ))
    }

    fn group_rule_row(
        &self,
        group: &ProjectGroup,
        index: usize,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rule = &group.rules[index];
        let target = group
            .projects
            .iter()
            .find(|project| project.id == rule.project_id)
            .map_or(rule.project_id.as_str(), |project| project.name.as_str());
        let group_id = group.id.clone();
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(6.))
                    .truncate()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_XS))
                    .child(format!("{} = {} → {target}", rule.field, rule.equals)),
            )
            .child(
                ui::icon_button(("pg-rule-rm", index), IconName::Close, ui)
                    .size(px(24.))
                    .tooltip(ui::tooltip(tr("Remove rule"), None))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.remove_rule_from_group(&group_id, index, cx)
                    })),
            )
            .into_any_element()
    }
}
