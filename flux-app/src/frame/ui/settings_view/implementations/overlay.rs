use gpui::{App, Context, SharedString, Window};

use crate::frame::ui::settings_view::{Handles, Section, SettingsView};
use crate::workspace::Workspace;

/// Opens Settings, or closes them if open (the gear, ⌘,).
pub fn toggle(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    #[cfg(feature = "scenario")]
    let section = scenario_section().unwrap_or(Section::Theme);
    #[cfg(not(feature = "scenario"))]
    let section = Section::Theme;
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
    show(workspace, Section::Plugins, Some(id), window, cx, true);
}

/// Opens Settings (replacing open ones when `replace`, toggling them otherwise).
fn show(
    workspace: &mut Workspace,
    section: Section,
    plugin: Option<SharedString>,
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
        SettingsView::new(handles, section, plugin, window, cx)
    });
}

/// With the `scenario` feature, `FLUX_SCENARIO_SETTINGS=plugins` (or `plugin:<id>`, `system`…)
/// opens Settings on that section: a scenario can't click the sidebar.
#[cfg(feature = "scenario")]
fn scenario_section() -> Option<Section> {
    let section = std::env::var("FLUX_SCENARIO_SETTINGS").ok()?;
    Some(match section.as_str() {
        "theme" => Section::Theme,
        "interface" => Section::Interface,
        "file-icons" => Section::FileIcons,
        "language" => Section::Language,
        "system" => Section::System,
        "updates" => Section::Updates,
        "editor" => Section::Editor,
        "language-servers" => Section::LanguageServers,
        "plugins" => Section::Plugins,
        "notifications" => Section::Notifications,
        "version-control" => Section::VersionControl,
        "claude" | "agents" => Section::Claude,
        "about" => Section::About,
        "memory" => Section::Memory,
        other => Section::Plugin(other.strip_prefix("plugin:")?.to_string().into()),
    })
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
