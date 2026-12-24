//! The menus of the list: a problem's and a file's.

use std::path::Path;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{Context, DismissEvent, Entity, Focusable as _, Pixels, Point, Window};

use crate::actions::FixProblemsWithClaude;
use crate::diagnostics::Problem;
use crate::ui::problems::{CopyMessage, JumpToSource, PanelMenu, ProblemsPanel, ShowActions};
use flux_base::actions::{Ask, label_for};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, agent_brand_color, agent_icon_name};
use flux_base::theme::Theme;

/// "Fix with <agent>" of the menus; nothing without an agent.
fn fix_entry(
    menu: ContextMenu,
    path: &Path,
    problems: Vec<Problem>,
    cx: &Context<ContextMenu>,
) -> ContextMenu {
    let Some(factory) = flux_base::agent_registry::default_enabled_factory(cx) else {
        return menu;
    };
    let agent = factory.descriptor();
    menu.entry_with_icon(
        label_for(Ask::Fix, &agent.name),
        agent_icon_name(&agent.icon),
        agent_brand_color(agent, Theme::ui(cx)),
        FixProblemsWithClaude {
            path: path.to_path_buf(),
            problems,
        },
    )
}

impl ProblemsPanel {
    pub(in crate::ui::problems) fn open_problem_menu(
        &mut self,
        path: Arc<Path>,
        at: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(problem) = self.files.of(&path).get(at).cloned() else {
            return;
        };
        self.selected = Some((path.clone(), at));
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx)
                .entry(tr("Jump to Source"), JumpToSource)
                .icon(IconName::ArrowUpRight)
                .entry(tr("Show Context Actions"), ShowActions)
                .icon(IconName::Bulb);
            fix_entry(menu, &path, vec![problem], cx)
                .separator()
                .entry(tr("Copy"), CopyMessage)
                .icon(IconName::Copy)
        });
        self.show_menu(menu, position, window, cx);
    }

    /// A file's heading offers the whole file to the agent.
    pub(in crate::ui::problems) fn open_file_menu(
        &mut self,
        path: Arc<Path>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.files.of(&path).is_empty() {
            return;
        }
        let problems = self.files.of(&path).to_vec();
        self.selected = Some((path.clone(), 0));
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx)
                .entry(tr("Jump to Source"), JumpToSource)
                .icon(IconName::ArrowUpRight);
            fix_entry(menu, &path, problems, cx)
        });
        self.show_menu(menu, position, window, cx);
    }

    fn show_menu(
        &mut self,
        menu: Entity<ContextMenu>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The menu's commands go to the panel: they are its own.
        window.focus(&self.focus_handle);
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
        self.menu = Some(PanelMenu {
            menu,
            position,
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
        let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
        self.menu = None;
        if had_focus {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }
}
