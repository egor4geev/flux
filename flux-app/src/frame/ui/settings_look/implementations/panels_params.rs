//! The parameters of Settings → Panels.

use std::rc::Rc;

use gpui::App;

use crate::base::icons::IconName;
use crate::base::params::{Choice, Control, Param};
use crate::base::settings::{self, FirstPanel, PanelsSettings, StatusItem, ToolZone};
use crate::frame::ui::launchpad::{PlacedTool, indicator_name, placed_tools, send_tool, zone_name};
use crate::frame::ui::settings_look::implementations::tool_steps::{
    known, reordered, restore_order, zone_of,
};
use crate::i18n::tr;
use crate::plugins::PluginStore;

/// What the ids of the tools' places and of the indicators begin with.
pub(in crate::frame::ui::settings_look) const TOOL: &str = "panels.tools.";

pub(in crate::frame::ui::settings_look) const STATUS: &str = "panels.status.";

const ORDER: &str = "panels.tools.order";

/// The indicators whose parameters are on other pages: Memory's and Claude Code's.
const ELSEWHERE: [&str; 2] = ["memory", "limits"];

/// What a project opens with, the strips and the bar, the place of every tool, the indicators.
pub(in crate::frame::ui) fn panels_params(plugins: &PluginStore, cx: &App) -> Vec<Param> {
    params(
        &settings::panels(cx),
        &placed_tools(plugins, cx),
        crate::agents::enabled(cx),
    )
}

fn params(panels: &PanelsSettings, tools: &[PlacedTool], agents: bool) -> Vec<Param> {
    let mut params = Vec::new();
    params.push(first(panels, agents));
    if panels.first == FirstPanel::Agents && agents {
        params.push(console(panels));
    }
    params.extend(workspace(panels));
    params.extend(places(panels, tools));
    let indicators = indicators()
        .filter(|item| !ELSEWHERE.contains(&item.id))
        .map(|item| indicator(item, panels.status_shown(item.id), item.shown));
    params.extend(indicators);
    params
}

/// What a project opens with and whether the console stands on the left then, for the first run:
/// the same parameters without the rest of the page.
pub(crate) fn opening_params(cx: &App) -> (Param, Param) {
    let panels = settings::panels(cx);
    (first(&panels, crate::agents::enabled(cx)), console(&panels))
}

fn change(cx: &mut App, change: impl FnOnce(&mut PanelsSettings)) {
    settings::update_panels(cx, change);
    cx.refresh_windows();
}

fn first(panels: &PanelsSettings, agents: bool) -> Param {
    let with_icon = |value: FirstPanel, label, icon| Choice {
        icon: Some(icon),
        ..Choice::new(value.key(), label)
    };
    let hint = match agents {
        true => tr("What opens in the middle when you enter a project."),
        false => tr("Agents are turned off in Settings → Agents: a project opens with its files."),
    };
    Param::new(
        "panels.first",
        tr("Start with"),
        Control::Segments(vec![
            with_icon(FirstPanel::Agents, tr("Agents"), IconName::Agents),
            with_icon(FirstPanel::Files, tr("Files"), IconName::Folder),
        ]),
        panels.first.key(),
        FirstPanel::default().key(),
        |value, _, cx| {
            if let Some(first) = value.as_str().and_then(FirstPanel::from_key) {
                change(cx, |panels| panels.first = first);
            }
        },
    )
    .heading(tr("When a project opens"))
    .hint(hint)
    .enabled(agents)
}

fn console(panels: &PanelsSettings) -> Param {
    Param::switch(
        "panels.console",
        tr("Show the agents’ console on the left"),
        panels.console,
        true,
        |on, _, cx| change(cx, |panels| panels.console = on),
    )
    .heading(tr("When a project opens"))
    .hint(tr("The list of chats and folders beside the conversation."))
}

fn workspace(panels: &PanelsSettings) -> [Param; 4] {
    let heading = tr("Workspace area");
    [
        Param::switch(
            "panels.strips",
            tr("Strips with the tools"),
            panels.strips,
            true,
            |on, _, cx| change(cx, |panels| panels.strips = on),
        )
        .heading(heading)
        .hint(tr(
            "Buttons at the sides of the window. Off, a tool opens from the menu “All tools” and by its keys.",
        )),
        Param::switch(
            "panels.title_button",
            tr("Button of the side panel"),
            panels.title_button,
            true,
            |on, _, cx| change(cx, |panels| panels.title_button = on),
        )
        .heading(heading)
        .hint(tr(
            "In the title bar: hides the side panel and brings it back.",
        )),
        Param::switch(
            "panels.status_bar",
            tr("Status bar"),
            panels.status_bar,
            true,
            |on, _, cx| change(cx, |panels| panels.status_bar = on),
        )
        .heading(heading)
        .hint(tr("The line with the indicators at the bottom of the window.")),
        Param::switch(
            "panels.breadcrumbs",
            tr("Path to File"),
            panels.breadcrumbs,
            true,
            |on, _, cx| change(cx, |panels| panels.breadcrumbs = on),
        )
        .heading(heading)
        .hint(tr("The folders of the open file under the tabs.")),
    ]
}

/// Where each tool stands, then whether their order is the user's own.
fn places(panels: &PanelsSettings, tools: &[PlacedTool]) -> Vec<Param> {
    let all = Rc::new(known(tools));
    let place = |zone: ToolZone| Choice::new(zone.key(), zone_name(zone));
    let mut params: Vec<Param> = tools
        .iter()
        .map(|tool| {
            let (id, all_tools) = (tool.id.clone(), all.clone());
            Param::new(
                format!("{TOOL}{}", tool.id),
                tool.label.clone(),
                Control::Select(ToolZone::ALL.map(place).to_vec()),
                zone_of(&tool.id, &panels.tools, &all).key(),
                tool.zone.key(),
                move |value, _, cx| {
                    let zone = ToolZone::ALL.into_iter().find(|zone| *value == zone.key());
                    if let Some(zone) = zone {
                        send_tool(&id, zone, &all_tools, cx);
                    }
                },
            )
            .heading(tr("Places of the tools"))
            .words(tr("strip button icon"))
        })
        .collect();
    // It has no row of its own while the order is the default one: the scheme changes it.
    if reordered(&panels.tools, &all) {
        params.push(
            Param::new(
                ORDER,
                tr("Order of the tools"),
                Control::Own(Vec::new()),
                tr("your own"),
                tr("as in a new profile"),
                move |_, _, cx| change(cx, |panels| restore_order(&mut panels.tools, &all)),
            )
            .heading(tr("Places of the tools")),
        );
    }
    params
}

/// The indicators of the status bar in their order there, the plugins' ones as one.
pub(in crate::frame::ui::settings_look) fn indicators() -> impl Iterator<Item = StatusItem> {
    let plugins = StatusItem {
        id: "plugins",
        shown: true,
    };
    settings::status_items().iter().flat_map(move |item| {
        let after = (item.id == "limits").then_some(plugins);
        std::iter::once(*item).chain(after)
    })
}

fn indicator(item: StatusItem, shown: bool, default: bool) -> Param {
    Param::switch(
        format!("{STATUS}{}", item.id),
        indicator_name(item.id),
        shown,
        default,
        move |on, _, cx| {
            settings::set_status_shown(item.id, on, cx);
            cx.refresh_windows();
        },
    )
    .heading(tr("Status bar"))
    .words(tr("indicator"))
}

/// The switches of all the indicators, in the status bar's order. `own` are the page's parameters; the
/// others set what a parameter of another page sets.
pub(in crate::frame::ui::settings_look) fn status_rows(
    mut own: Vec<Param>,
    cx: &App,
) -> Vec<Param> {
    indicators()
        .map(|item| {
            let id = format!("{STATUS}{}", item.id);
            match own.iter().position(|param| param.id == id) {
                Some(at) => own.swap_remove(at),
                None => indicator(item, settings::status_shown(item.id, cx), item.shown),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools() -> Vec<PlacedTool> {
        [
            ("agents", ToolZone::LeftTop),
            ("project", ToolZone::LeftTop),
            ("terminal", ToolZone::Hidden),
            ("plugin:ann.notes/main", ToolZone::LeftBottom),
        ]
        .map(|(id, zone)| PlacedTool {
            id: id.into(),
            label: id.into(),
            icon: "icons/puzzle.svg".into(),
            zone,
        })
        .to_vec()
    }

    fn changed(params: &[Param]) -> Vec<&str> {
        params
            .iter()
            .filter(|param| param.changed())
            .map(|param| param.id.as_ref())
            .collect()
    }

    fn made(panels: &PanelsSettings) -> Vec<Param> {
        params(panels, &tools(), true)
    }

    #[test]
    fn a_new_profile_has_nothing_changed() {
        let params = made(&PanelsSettings::default());
        assert!(changed(&params).is_empty());
        let mut ids: Vec<&str> = params.iter().map(|param| param.id.as_ref()).collect();
        for id in [
            "panels.first",
            "panels.console",
            "panels.strips",
            "panels.title_button",
            "panels.status_bar",
            "panels.breadcrumbs",
            "panels.tools.terminal",
            "panels.tools.plugin:ann.notes/main",
            "panels.status.branch",
            "panels.status.plugins",
            "panels.status.notifications",
        ] {
            assert!(ids.contains(&id), "{id}");
        }
        // The switches of the memory and the limits are parameters of other pages.
        for id in [
            "memory.status_bar",
            "panels.status.memory",
            "panels.status.limits",
            ORDER,
        ] {
            assert!(!ids.contains(&id), "{id}");
        }
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }

    #[test]
    fn the_order_and_the_places_change_apart() {
        let all = known(&tools());
        let mut panels = PanelsSettings::default();
        panels
            .tools
            .place("project", ToolZone::LeftTop, Some("agents"), &all);
        assert_eq!(changed(&made(&panels)), [ORDER]);
        restore_order(&mut panels.tools, &all);
        assert!(changed(&made(&panels)).is_empty());
        panels
            .tools
            .place("terminal", ToolZone::RightTop, None, &all);
        assert_eq!(changed(&made(&panels)), ["panels.tools.terminal"]);
    }

    #[test]
    fn the_console_is_asked_about_only_with_agents() {
        let files = PanelsSettings {
            first: FirstPanel::Files,
            ..PanelsSettings::default()
        };
        let has_console =
            |params: &[Param]| params.iter().any(|param| param.id == "panels.console");
        assert!(has_console(&made(&PanelsSettings::default())));
        assert!(!has_console(&made(&files)));
        let off = params(&PanelsSettings::default(), &tools(), false);
        assert!(!has_console(&off) && !off[0].enabled);
    }

    #[test]
    fn every_indicator_has_a_name_of_its_own() {
        let mut names: Vec<&str> = indicators().map(|item| indicator_name(item.id)).collect();
        assert_eq!(names.len(), settings::status_items().len() + 1);
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), settings::status_items().len() + 1);
    }
}
