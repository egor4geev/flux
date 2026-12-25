use flux_flow::{FlowScope, ProjectEntry, ProjectGroup, ProjectRouteRule};
use gpui::{App, Context};

use crate::ui::editor::FlowsView;
use flux_base::i18n::tr;

impl FlowsView {
    // --- Project Groups Helpers (Flow Settings) ---

    pub(in crate::ui) fn project_groups(&self, cx: &App) -> Vec<ProjectGroup> {
        self.model(cx)
            .map(|m| m.read(cx).snapshot().project_groups.clone())
            .unwrap_or_default()
    }

    pub(super) fn mutate_project_groups(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Vec<ProjectGroup>),
    ) {
        let Some(model) = self.model(cx) else {
            return;
        };
        let mut groups = model.read(cx).snapshot().project_groups.clone();
        f(&mut groups);
        model.update(cx, |m, cx| m.set_project_groups(groups, cx));
        cx.notify();
    }

    pub(in crate::ui) fn create_project_group(&mut self, raw_name: &str, cx: &mut Context<Self>) {
        let name = raw_name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let slug: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        let base_id = if slug.is_empty() {
            "group".to_string()
        } else {
            slug
        };
        let existing = self.project_groups(cx);
        let mut id = base_id.clone();
        let mut n = 2usize;
        while existing.iter().any(|g| g.id == id) {
            id = format!("{base_id}-{n}");
            n += 1;
        }
        let initial_projects = self
            .project_root
            .as_ref()
            .map(|path| {
                let pname = path
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "project".to_string());
                vec![ProjectEntry {
                    id: pname.to_ascii_lowercase(),
                    name: pname,
                    path: path.clone(),
                }]
            })
            .unwrap_or_default();
        let default_project = initial_projects.first().map(|p| p.id.clone());
        let created_id = id.clone();
        self.mutate_project_groups(cx, move |groups| {
            groups.push(ProjectGroup {
                id,
                name,
                projects: initial_projects,
                rules: Vec::new(),
                default_project,
            });
        });
        self.group_name_input.update(cx, |i, cx| i.set_text("", cx));
        self.form_scope = FlowScope::ProjectGroup {
            group_id: created_id,
        };
        self.on_form_edited(cx);
    }

    pub(in crate::ui) fn delete_project_group(&mut self, group_id: &str, cx: &mut Context<Self>) {
        let gid = group_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            groups.retain(|g| g.id != gid);
        });
        if matches!(&self.form_scope, FlowScope::ProjectGroup { group_id: cur } if cur == group_id)
        {
            self.form_scope = FlowScope::Global;
            self.on_form_edited(cx);
        }
    }

    pub(in crate::ui) fn add_project_to_group(
        &mut self,
        group_id: &str,
        raw_path: &str,
        cx: &mut Context<Self>,
    ) {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            return;
        }
        let Some(path) = crate::services::editor::project_directory(trimmed) else {
            self.show_notice(tr("Folder does not exist"), true, cx);
            return;
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| trimmed.to_string());
        let base_pid: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        let gid = group_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            if let Some(group) = groups.iter_mut().find(|g| g.id == gid) {
                if group.projects.iter().any(|p| p.path == path) {
                    return;
                }
                let base = if base_pid.is_empty() {
                    "repo".to_string()
                } else {
                    base_pid
                };
                let mut pid = base.clone();
                let mut n = 2usize;
                while group.projects.iter().any(|p| p.id == pid) {
                    pid = format!("{base}-{n}");
                    n += 1;
                }
                if group.default_project.is_none() {
                    group.default_project = Some(pid.clone());
                }
                group.projects.push(ProjectEntry {
                    id: pid,
                    name,
                    path,
                });
            }
        });
        self.group_project_path_input
            .update(cx, |i, cx| i.set_text("", cx));
    }

    pub(in crate::ui) fn remove_project_from_group(
        &mut self,
        group_id: &str,
        project_id: &str,
        cx: &mut Context<Self>,
    ) {
        let gid = group_id.to_string();
        let pid = project_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            if let Some(group) = groups.iter_mut().find(|g| g.id == gid) {
                group.projects.retain(|p| p.id != pid);
                group.rules.retain(|r| r.project_id != pid);
                if group.default_project.as_deref() == Some(pid.as_str()) {
                    group.default_project = group.projects.first().map(|p| p.id.clone());
                }
            }
        });
    }

    pub(in crate::ui) fn set_group_default_project(
        &mut self,
        group_id: &str,
        project_id: &str,
        cx: &mut Context<Self>,
    ) {
        let gid = group_id.to_string();
        let pid = project_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            if let Some(group) = groups.iter_mut().find(|g| g.id == gid) {
                group.default_project = Some(pid);
            }
        });
    }

    pub(in crate::ui) fn add_rule_to_group(&mut self, group_id: &str, cx: &mut Context<Self>) {
        let field = self
            .group_rule_field_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let equals = self
            .group_rule_equals_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        if field.is_empty() || equals.is_empty() {
            return;
        }
        let target = self.group_rule_target_project.clone();
        let gid = group_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            if let Some(group) = groups.iter_mut().find(|g| g.id == gid) {
                let project_id = target
                    .filter(|t| group.projects.iter().any(|p| &p.id == t))
                    .or_else(|| group.projects.first().map(|p| p.id.clone()));
                if let Some(project_id) = project_id {
                    group.rules.push(ProjectRouteRule {
                        field,
                        equals,
                        project_id,
                    });
                }
            }
        });
        self.group_rule_equals_input
            .update(cx, |i, cx| i.set_text("", cx));
    }

    pub(in crate::ui) fn remove_rule_from_group(
        &mut self,
        group_id: &str,
        idx: usize,
        cx: &mut Context<Self>,
    ) {
        let gid = group_id.to_string();
        self.mutate_project_groups(cx, move |groups| {
            if let Some(group) = groups.iter_mut().find(|g| g.id == gid)
                && idx < group.rules.len()
            {
                group.rules.remove(idx);
            }
        });
    }
}
