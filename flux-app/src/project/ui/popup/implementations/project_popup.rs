use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, ClickEvent, Context, DismissEvent, Div, EventEmitter, FocusHandle,
    Focusable, FontWeight, MouseButton, Render, Stateful, WeakEntity, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::start_screen::shorten_path;
use crate::i18n::tr;
use crate::project::ui::popup::{
    Confirm, ConfirmInNewWindow, Dismiss, Project, ProjectPopup, Remove, SelectNext,
    SelectPrevious, TILE_SIZE, branch_label, open_in_new_window, path_budget, projects_of, tile,
};
use crate::workspace::{self, Workspace};

pub(in crate::project::ui::popup) const WIDTH: f32 = 400.;

/// The rows are inset from the popup's edges (as the context menu's items); a row's radius is the
/// popup's minus the inset.
const INSET: f32 = 6.;

/// A project: the tile, the name over the path.
const ROW_HEIGHT: f32 = 46.;

/// «Open…», as a context menu item.
const ACTION_HEIGHT: f32 = 30.;

const FOOTER_HEIGHT: f32 = 34.;

// --- The popup ---

impl ProjectPopup {
    pub(in crate::project::ui::popup) fn new(
        workspace: WeakEntity<Workspace>,
        projects: Vec<Project>,
        cx: &mut App,
    ) -> Self {
        // The first project to switch to; without one, «Open…».
        let selected = projects
            .iter()
            .position(|project| !project.current)
            .unwrap_or(projects.len());
        Self {
            workspace,
            projects,
            selected,
            focus_handle: cx.focus_handle(),
        }
    }

    /// Projects, «Open…» and «Start a New Project».
    fn row_count(&self) -> usize {
        self.projects.len() + 2
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.row_count();
        self.selected = if forward {
            (self.selected + 1) % count
        } else {
            (self.selected + count - 1) % count
        };
        cx.notify();
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.selected != index {
            self.selected = index;
            cx.notify();
        }
    }

    /// Opens the row: a project (in this window or a new one, as the settings say; in a new one
    /// with ⌥), «Open…», the form of a new one. The current project only closes the popup.
    fn confirm(
        &mut self,
        index: usize,
        new_window: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let workspace = self.workspace.clone();
        let project = self.projects.get(index).cloned();
        cx.emit(DismissEvent);
        match project {
            Some(project) if project.current => {}
            // After the popup is gone and focus is back where it was: the question "This Window
            // or New Window" and the new window come over a settled window.
            Some(project) => window.defer(cx, move |window, cx| {
                workspace
                    .update(cx, |workspace, cx| match new_window {
                        true => open_in_new_window(workspace, project.path, window, cx),
                        false => workspace.open_project(project.path, Vec::new(), window, cx),
                    })
                    .ok();
            }),
            None => {
                let action: Box<dyn Action> = match index == self.projects.len() {
                    true => Box::new(workspace::Open),
                    false => Box::new(workspace::NewProject),
                };
                window.defer(cx, |window, cx| window.dispatch_action(action, cx))
            }
        }
    }

    /// Forgets a project: it leaves the recent list (and the start screen), the next one moves up.
    /// The current project stays.
    fn remove(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.projects.get(index).filter(|project| !project.current) else {
            return;
        };
        let path = project.path.clone();
        let projects = self
            .workspace
            .update(cx, |workspace, cx| {
                workspace.forget_recent(&path, cx);
                projects_of(workspace, window, cx)
            })
            .ok();
        if let Some(projects) = projects {
            self.projects = projects;
        } else {
            self.projects.remove(index);
        }
        // The row below takes the place; past the last project — the one above, else «Open…».
        let last_project = self.projects.len().checked_sub(1);
        self.selected = match last_project {
            Some(last) if index > last => last,
            Some(_) => index,
            None => 0,
        };
        if self
            .projects
            .get(self.selected)
            .is_some_and(|project| project.current)
        {
            self.selected = (self.selected + 1).min(self.projects.len());
        }
        cx.notify();
    }

    fn render_project(
        &self,
        index: usize,
        project: &Project,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let selected = self.selected == index;
        let badge = if project.current {
            Some(ui::badge(tr("current"), ui.accent_text))
        } else if project.open_elsewhere {
            Some(ui::badge(tr("in another window"), ui.success))
        } else {
            None
        };
        let remove = (!project.current && selected).then(|| {
            ui::icon_button(("project-popup-remove", index), IconName::Close, ui)
                .flex_none()
                .tooltip(ui::tooltip(
                    tr("Remove from Recent Projects"),
                    Some("⌫".into()),
                ))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.remove(index, window, cx)
                }))
        });
        let path = shorten_path(
            &tilde(&project.path),
            path_budget(project.branch.as_deref()),
        );
        div()
            .id(("project-popup-project", index))
            .h(px(ROW_HEIGHT))
            .px_2()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .rounded(px(RADIUS_MD))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.list_selected))
            // The whole path, when the row had to shorten it.
            .tooltip(ui::tooltip(tilde(&project.path), None))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.select(index, cx)
                }
            }))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.confirm(index, event.modifiers().alt, window, cx)
            }))
            .child(tile(&project.initials, project.hue))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.foreground)
                                    .child(project.name.clone()),
                            )
                            .children(badge),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(theme::TEXT_SM))
                            .child(div().min_w_0().truncate().text_color(ui.dim).child(path))
                            .children(
                                project
                                    .branch
                                    .as_deref()
                                    .map(|branch| branch_label(branch, ui)),
                            ),
                    ),
            )
            .children(remove)
    }

    /// The row `index` under the projects: «Open…» with ⌘O (the system's folder panel), «Start a New
    /// Project».
    fn render_action(
        &self,
        index: usize,
        name: IconName,
        label: &'static str,
        action: &dyn Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let selected = self.selected == index;
        let keys = ui::shortcut_for(action, cx);
        div()
            .id(("project-popup-action", index))
            .h(px(ACTION_HEIGHT))
            .px_2()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.list_selected))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.select(index, cx)
                }
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.confirm(index, false, window, cx)
            }))
            // Level with the tiles' middle: the icon sits where a tile's letters would.
            .child(
                div()
                    .flex_none()
                    .w(px(TILE_SIZE))
                    .flex()
                    .justify_center()
                    .child(icon(name, ui.text_muted).size(px(15.))),
            )
            .child(div().flex_1().text_color(ui.foreground).child(label))
            .children(keys.map(|keys| ui::keys(&keys, ui)))
    }

    fn render_empty(&self, ui: UiColors) -> Div {
        div()
            .h(px(ROW_HEIGHT))
            .px_2()
            .flex()
            .items_center()
            .gap_3()
            .text_color(ui.dim)
            .child(
                div()
                    .flex_none()
                    .w(px(TILE_SIZE))
                    .flex()
                    .justify_center()
                    .child(icon(IconName::Clock, ui.dim).size(px(15.))),
            )
            .child(tr("Projects you open will appear here"))
    }
}

impl EventEmitter<DismissEvent> for ProjectPopup {}

impl Focusable for ProjectPopup {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ProjectPopup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let projects: Vec<AnyElement> = self
            .projects
            .clone()
            .iter()
            .enumerate()
            .map(|(index, project)| self.render_project(index, project, cx).into_any_element())
            .collect();
        let below = self.projects.len();
        let open = self.render_action(
            below,
            IconName::FolderOpen,
            tr("Open…"),
            &workspace::Open,
            cx,
        );
        let new = self.render_action(
            below + 1,
            IconName::FolderPlus,
            tr("Start a New Project"),
            &workspace::NewProject,
            cx,
        );
        let others = self.projects.iter().any(|project| !project.current);
        let hints: &[(&str, &str)] = if others {
            &[
                ("↵", tr("open")),
                ("⌥↵", tr("new window")),
                ("⌫", tr("remove")),
            ]
        } else {
            &[("↵", tr("open")), ("esc", tr("close"))]
        };
        crate::base::popup::panel(ui)
            .id("project-popup")
            .key_context("ProjectPopup")
            .track_focus(&self.focus_handle)
            .occlude()
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &Confirm, window, cx| {
                this.confirm(this.selected, false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ConfirmInNewWindow, window, cx| {
                this.confirm(this.selected, true, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &Remove, window, cx| this.remove(this.selected, window, cx)),
            )
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .child(
                div()
                    .px(px(INSET + 8.))
                    .pt_3()
                    .pb_1p5()
                    .child(ui::section_label(tr("Recent Projects"), ui)),
            )
            .child(
                div()
                    .px(px(INSET))
                    .pb(px(INSET))
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .children(projects)
                    .when(!others, |list| list.child(self.render_empty(ui))),
            )
            .child(ui::divider(ui))
            .child(div().p(px(INSET)).children([open, new]))
            .child(ui::divider(ui))
            .child(
                div()
                    .flex_none()
                    .h(px(FOOTER_HEIGHT))
                    .px(px(INSET + 8.))
                    .flex()
                    .items_center()
                    .child(ui::hint_bar(hints, ui)),
            )
    }
}
