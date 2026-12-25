//! The menus of the page: the task's project, agent and mode, and a project of the list.

use std::path::PathBuf;

use flux_agent::ModeRole;
use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable, PathPromptOptions, Pixels, Point, Window};

use crate::agents::{self, composer::mode_role_label};
use crate::base::agent_registry;
use crate::base::context_menu::ContextMenu;
use crate::base::theme::Theme;
use crate::frame::actions::{
    ChooseTaskAgent, ChooseTaskMode, ChooseTaskProject, ForgetProject, OpenInNewWindow, PinProject,
    RevealProject,
};
use crate::frame::ui::start_screen::{PageMenu, StartPage, StartPageEvent, Stop, display_name};
use crate::i18n::{tr, trf};
use crate::project::recent;

/// How many projects the task's menu lists.
const MENU_PROJECTS: usize = 10;

impl StartPage {
    /// The menu of the card's choice `stop`, under it.
    pub(in crate::frame::ui::start_screen) fn open_choice(
        &mut self,
        stop: Stop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = match stop {
            Stop::Project => 0,
            Stop::Agent => 1,
            Stop::Mode => 2,
            _ => return,
        };
        let from_field = self.field.focus_handle(cx).is_focused(window);
        // The menu's action goes to the page from where the keyboard was.
        window.focus(&self.focus);
        let menu = match stop {
            Stop::Project => self.project_menu(window, cx),
            Stop::Agent => self.agent_menu(window, cx),
            _ => self.mode_menu(window, cx),
        };
        let Some(menu) = menu else { return };
        let position = self.chips[index].get().bottom_left();
        self.show_menu(menu, position, from_field, window, cx);
    }

    fn project_menu(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<ContextMenu>> {
        let chosen = self.task_project(cx);
        let root = self.root(cx);
        let mut roots: Vec<PathBuf> = root.iter().chain(&chosen).cloned().collect();
        let known = self.projects.iter().filter(|project| !project.missing);
        roots.extend(known.map(|project| project.root.clone()));
        let mut seen: Vec<PathBuf> = Vec::new();
        for root in roots {
            if !seen.contains(&root) {
                seen.push(root);
            }
        }
        seen.truncate(MENU_PROJECTS);
        Some(cx.new(|cx| {
            let mut menu = ContextMenu::new(window, cx).title(tr("Project"));
            for project in seen {
                let checked = chosen.as_ref() == Some(&project);
                let name = display_name(&project);
                menu = menu.check_entry(name, checked, ChooseTaskProject(Some(project)));
            }
            menu = menu
                .separator()
                .entry(tr("Another Folder…"), super::keys::ChooseTaskFolder);
            menu.check_entry(tr("No Project"), chosen.is_none(), ChooseTaskProject(None))
        }))
    }

    fn agent_menu(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<ContextMenu>> {
        let chosen = self
            .task_agent(cx)
            .map(|agent| agent.descriptor().id.clone());
        let ready = self.ready_agents(cx);
        let others: Vec<String> = agent_registry::all_factories(cx)
            .into_iter()
            .map(|agent| agent.descriptor().clone())
            .filter(|agent| ready.iter().all(|known| known.descriptor().id != agent.id))
            .map(|agent| agent.name)
            .collect();
        Some(cx.new(|cx| {
            let mut menu = ContextMenu::new(window, cx).title(tr("Agent"));
            for agent in ready {
                let agent = agent.descriptor();
                menu = menu.check_entry(
                    agent.name.clone(),
                    chosen.as_ref() == Some(&agent.id),
                    ChooseTaskAgent(agent.id.as_str().to_string()),
                );
            }
            menu = menu.separator();
            for name in others {
                menu = menu.entry(trf("Connect {0}…", &[&name]), agents::OpenSettings);
            }
            menu
        }))
    }

    fn mode_menu(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<ContextMenu>> {
        let agent = self.task_agent(cx)?;
        let chosen = self.task_mode(&agent, cx).map(|mode| mode.id);
        let modes = self.agent_modes(&agent, cx);
        let ui = Theme::ui(cx);
        Some(cx.new(|cx| {
            let mut menu = ContextMenu::new(window, cx).title(tr("Permission Mode"));
            for mode in modes {
                let label = mode_role_label(mode.role, &mode.name);
                let chosen = chosen.as_ref() == Some(&mode.id);
                // Bypass permissions stands apart: nothing is checked in it.
                if mode.role == ModeRole::BypassPermissions {
                    menu = menu.separator().entry_with_icon(
                        label,
                        crate::base::icons::IconName::Warning,
                        ui.error,
                        ChooseTaskMode(mode.id),
                    );
                } else {
                    menu = menu.check_entry(label, chosen, ChooseTaskMode(mode.id));
                }
            }
            menu
        }))
    }

    /// The menu of a project of the list (the right button).
    pub(in crate::frame::ui::start_screen) fn open_project_menu(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.projects.get(index).cloned() else {
            return;
        };
        self.row = index;
        self.stop = Stop::List;
        window.focus(&self.focus);
        let there = !project.missing;
        let root = project.root;
        let pin = PinProject {
            root: root.clone(),
            pinned: !project.pinned,
        };
        let menu = cx.new(|cx| {
            ContextMenu::new(window, cx)
                .entry_if(
                    there,
                    tr("Open in New Window"),
                    OpenInNewWindow(root.clone()),
                )
                .entry_if(there, tr("Reveal in Finder"), RevealProject(root.clone()))
                .separator()
                .entry(
                    if project.pinned {
                        tr("Unpin")
                    } else {
                        tr("Pin")
                    },
                    pin,
                )
                .entry(tr("Remove from Recent Projects"), ForgetProject(root))
        });
        self.show_menu(menu, position, false, window, cx);
    }

    fn show_menu(
        &mut self,
        menu: Entity<ContextMenu>,
        position: Point<Pixels>,
        from_field: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus = menu.focus_handle(cx);
        let subscriptions = [
            cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
                this.close_menu(menu, window, cx)
            }),
            cx.on_focus_out(&focus, window, {
                let menu = menu.clone();
                move |this, _, window, cx| this.close_menu(&menu, window, cx)
            }),
        ];
        window.focus(&focus);
        self.menu = Some(PageMenu {
            menu,
            position,
            from_field,
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    fn close_menu(
        &mut self,
        menu: &Entity<ContextMenu>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.as_ref().is_none_or(|open| open.menu != *menu) {
            return;
        }
        let closed = self.menu.take();
        if menu.focus_handle(cx).contains_focused(window, cx) {
            match closed.is_some_and(|menu| menu.from_field) {
                true => window.focus(&self.field.focus_handle(cx)),
                false => window.focus(&self.focus),
            }
        }
        cx.notify();
    }

    // --- What the menus do ---

    pub(super) fn choose_project(
        &mut self,
        action: &ChooseTaskProject,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.project = Some(action.0.clone());
        self.sending.edited();
        cx.notify();
    }

    pub(super) fn choose_agent(
        &mut self,
        action: &ChooseTaskAgent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.agent = Some(action.0.clone());
        self.sending.edited();
        cx.notify();
    }

    pub(super) fn choose_mode(
        &mut self,
        action: &ChooseTaskMode,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(agent) = self.task_agent(cx) {
            let id = agent.descriptor().id.as_str().to_string();
            self.modes.insert(id, action.0.clone());
        }
        cx.notify();
    }

    /// Another folder for the task, chosen in the system's dialog.
    pub(super) fn choose_folder(
        &mut self,
        _: &super::keys::ChooseTaskFolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            this.update(cx, |this, cx| {
                if let Some(folder) = paths.into_iter().next() {
                    this.project = Some(Some(folder));
                    this.sending.edited();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn open_in_new_window(
        &mut self,
        action: &OpenInNewWindow,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(StartPageEvent::OpenInNewWindow(action.0.clone()));
    }

    pub(super) fn reveal_project(
        &mut self,
        action: &RevealProject,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.reveal_path(&action.0);
    }

    pub(super) fn pin_project(
        &mut self,
        action: &PinProject,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        recent::set_pinned(&action.root, action.pinned);
        self.refresh(cx);
        cx.notify();
    }

    pub(super) fn forget_project(
        &mut self,
        action: &ForgetProject,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Forgotten, it isn't pinned either: a pinned project would stay.
        recent::set_pinned(&action.0, false);
        cx.emit(StartPageEvent::Forgotten(action.0.clone()));
        self.projects.retain(|project| project.root != action.0);
        self.row = self.row.min(self.row_count().saturating_sub(1));
        cx.notify();
    }
}
