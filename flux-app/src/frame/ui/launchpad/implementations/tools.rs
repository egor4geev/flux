//! The tools of a window as the strips and the "…" menu show them.

use std::rc::Rc;

use gpui::{App, Entity, SharedString};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::settings::{TOOLS, ToolZone, plugin_tool_id};
use crate::frame::ui::launchpad::{PlacedTool, StripTool, Tool};
use crate::plugins::{PluginStore, ToggleToolWindow, ToolWindow};
use crate::workspace::Workspace;

/// The bundled plugins' windows that wait in the "…" menu until the user puts them on a strip.
const PLUGINS_OFF: [&str; 1] = ["plugin:flux.todo/todo"];

/// Every tool there is now, Flux's own first, in the default order.
pub fn tools(workspace: &Workspace, this: &Entity<Workspace>, cx: &App) -> Vec<StripTool> {
    let own = TOOLS.iter().filter_map(|spec| {
        let tool = Tool::from_id(spec.id).filter(|tool| workspace.tool_visible(*tool, cx))?;
        let badge = workspace.tool_badge(tool, cx);
        let action = tool.action();
        Some(StripTool {
            id: spec.id.into(),
            label: tool.label().into(),
            icon: tool.icon().path().into(),
            keys: ui::shortcut_for(tool.keys_action().as_ref(), cx),
            zone: spec.zone,
            open: workspace.tool_open(tool, cx),
            badge: badge.map(|count| (count, count_text(count))),
            alarm: workspace.tool_badge_alarm(tool, cx),
            dot: workspace.tool_dot(tool, cx).filter(|_| badge.is_none()),
            run: Rc::new(move |window, cx| window.dispatch_action(action.boxed_clone(), cx)),
        })
    });
    // A plugin's window among the editor's tabs has no button: it opens from the palette, its keys,
    // the plugin; nor have its dialog and the blocks of its Settings page (API 0.5).
    let plugins = plugin_windows(workspace.plugins.read(cx))
        .into_iter()
        .map(|(window, zone)| plugin_tool(workspace, window, zone, this, cx));
    own.chain(plugins).collect()
}

/// The same tools without what goes on in the window: for the page Panels of Settings, which may be
/// asked while the window is busy.
pub fn placed_tools(plugins: &PluginStore, cx: &App) -> Vec<PlacedTool> {
    let own = TOOLS.iter().filter_map(|spec| {
        let tool = Tool::from_id(spec.id)?;
        (tool != Tool::Agents || crate::agents::enabled(cx)).then(|| PlacedTool {
            id: spec.id.into(),
            label: tool.label().into(),
            icon: tool.icon().path().into(),
            zone: spec.zone,
        })
    });
    let plugins = plugin_windows(plugins)
        .into_iter()
        .map(|(window, zone)| PlacedTool {
            id: plugin_tool_id(&window.plugin, &window.id).into(),
            label: window.title.clone(),
            icon: window_icon(window),
            zone,
        });
    own.chain(plugins).collect()
}

/// The plugins' windows with buttons and where these stand by default, the ones of the left side first.
fn plugin_windows(plugins: &PluginStore) -> Vec<(&ToolWindow, ToolZone)> {
    let windows = plugins.tool_windows();
    let left = windows
        .iter()
        .filter(|window| window.on_left())
        .map(|window| (window, ToolZone::LeftTop));
    let right = windows
        .iter()
        .filter(|window| window.on_right())
        .map(|window| (window, ToolZone::LeftBottom));
    left.chain(right)
        .map(|(window, zone)| {
            let id = plugin_tool_id(&window.plugin, &window.id);
            let off = PLUGINS_OFF.contains(&id.as_str());
            (window, if off { ToolZone::Hidden } else { zone })
        })
        .collect()
}

fn window_icon(window: &ToolWindow) -> SharedString {
    window
        .icon
        .clone()
        .unwrap_or_else(|| SharedString::from(IconName::Puzzle.path()))
}

/// A plugin's window: its icon from the manifest (a puzzle piece without one), its title, its keys,
/// its mark in the corner.
fn plugin_tool(
    workspace: &Workspace,
    window: &ToolWindow,
    zone: ToolZone,
    this: &Entity<Workspace>,
    cx: &App,
) -> StripTool {
    let action = ToggleToolWindow {
        plugin: window.plugin.clone(),
        window: window.id.clone(),
    };
    let (key, this) = (window.key, this.downgrade());
    let id = plugin_tool_id(&window.plugin, &window.id);
    StripTool {
        id: id.into(),
        label: window.title.clone(),
        icon: window_icon(window),
        keys: ui::shortcut_for(&action, cx),
        zone,
        open: workspace.plugin_tool_open(window.key),
        badge: window.badge.as_ref().map(|badge| plugin_badge(badge)),
        alarm: false,
        dot: None,
        run: Rc::new(move |window, cx| {
            this.update(cx, |workspace, cx| {
                workspace.toggle_plugin_tool(key, false, window, cx)
            })
            .ok();
        }),
    }
}

/// The ids of the tools with their default zones, for the layout of the settings.
pub fn available(tools: &[StripTool]) -> Vec<(String, ToolZone)> {
    tools
        .iter()
        .map(|tool| (tool.id.to_string(), tool.zone))
        .collect()
}

/// A count as the corner shows it: «99+» past 99.
fn count_text(count: usize) -> String {
    if count > 99 {
        "99+".to_string()
    } else {
        count.to_string()
    }
}

/// A plugin's mark (`ui.set-badge`, API 0.5) as a count: a number shows as the corner shows
/// counts; other text, its first few characters (the bump counts it as one).
fn plugin_badge(badge: &str) -> (usize, String) {
    match badge.parse::<usize>() {
        Ok(count) => (count, count_text(count)),
        Err(_) => (1, badge.chars().take(3).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_a_count_or_a_few_characters() {
        assert_eq!(plugin_badge("7"), (7, "7".to_string()));
        assert_eq!(plugin_badge("140"), (140, "99+".to_string()));
        assert_eq!(plugin_badge("новое"), (1, "нов".to_string()));
    }
}
