use gpui::{App, Context, SharedString, Window};

use crate::frame::model::settings_view::Section;
#[cfg(feature = "scenario")]
use crate::frame::services::settings_view::scenario_section;
use crate::frame::ui::settings_view::{Handles, Remembered, SettingsView};
use crate::workspace::Workspace;

/// Opens Settings on the page they were closed on in this run, or closes them if open (the gear, ⌘,).
pub fn toggle(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let last = cx
        .try_global::<Remembered>()
        .and_then(|last| last.section.clone());
    #[cfg(feature = "scenario")]
    let last = last.or_else(scenario_section);
    let section = last.unwrap_or(Section::Appearance);
    show(workspace, section, None, window, cx, false);
}

/// Opens Settings on a section; open ones are replaced.
pub fn open(
    workspace: &mut Workspace,
    section: Section,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    show(workspace, section, None, window, cx, true);
}

/// Opens Settings on Plugins with the plugin `id` selected: after it is installed, from a
/// notification about it.
pub fn open_plugin(
    workspace: &mut Workspace,
    id: SharedString,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    open_at(workspace, Section::Plugins, id, window, cx);
}

/// Opens Settings on a page at the place `target`: a parameter by its id, on Plugins a plugin.
pub fn open_at(
    workspace: &mut Workspace,
    section: Section,
    target: SharedString,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    show(workspace, section, Some(target), window, cx, true);
}

/// Opens Settings (replacing open ones when `replace`, toggling them otherwise).
fn show(
    workspace: &mut Workspace,
    section: Section,
    target: Option<SharedString>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
    replace: bool,
) {
    if replace && is_open(workspace) {
        workspace.dismiss_modal(window, cx);
    }
    let handles = Handles {
        lsp: workspace.lsp.downgrade(),
        workspace: cx.weak_entity(),
        plugins: workspace.plugins.clone(),
        claude: workspace.claude.clone(),
    };
    workspace.toggle_dialog(window, cx, move |window, cx| {
        SettingsView::new(handles, section, target, window, cx)
    });
}

/// «About Flux» (or Help → Memory Report) with Settings closed (or without focus in them): the
/// active window opens them on the section — or the first window, when none is active (all of them
/// minimized). The action arrives while that window is being updated, so the window is updated
/// after.
pub(in crate::frame::ui::settings_view) fn open_in_active_window(section: Section, cx: &mut App) {
    let window = cx
        .active_window()
        .into_iter()
        .chain(cx.windows())
        .find_map(|window| window.downcast::<Workspace>());
    let Some(window) = window else {
        return;
    };
    cx.defer(move |cx| {
        window
            .update(cx, |workspace, window, cx| {
                open(workspace, section, window, cx)
            })
            .ok();
    });
}

/// Shown on the launchpad: whether Settings are open in this window.
pub fn is_open(workspace: &Workspace) -> bool {
    workspace.modal_is::<SettingsView>()
}
