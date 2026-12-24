//! The menus of the strips: every tool ("…") and a tool's own.

use std::rc::Rc;

use gpui::{App, Context, Corner, Pixels, Point, SharedString, WeakEntity, Window};

use crate::base::icons::IconName;
use crate::base::settings::{self, ToolZone};
use crate::frame::ui::launchpad::{
    ChoiceMenu, ChoiceRow, Choose, StripTool, available, pinned_zone, tools,
};
use crate::i18n::tr;
use crate::workspace::Workspace;

/// The menu of "…": a click opens a tool, the mark at the end of its row puts it on a strip or
/// takes it off.
pub fn open_all_tools(
    workspace: &mut Workspace,
    at: Point<Pixels>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let this = cx.weak_entity();
    close_open(workspace, window, cx);
    workspace.toggle_modal(window, cx, move |_, cx| {
        ChoiceMenu::new(tr("All Tools"), move |cx| tool_rows(&this, cx), cx)
    });
    workspace.anchor_modal_at(at, corner_at(at, window));
}

/// The menu of a tool's button: its places, off the strips, every tool.
pub(in crate::frame::ui::launchpad) fn open_tool_menu(
    workspace: &mut Workspace,
    id: SharedString,
    at: Point<Pixels>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(tool) = tools(workspace, &cx.entity(), cx)
        .into_iter()
        .find(|tool| tool.id == id)
    else {
        return;
    };
    let this = cx.weak_entity();
    let title = tool.label.clone();
    close_open(workspace, window, cx);
    workspace.toggle_modal(window, cx, move |_, cx| {
        ChoiceMenu::new(title, move |cx| place_rows(&this, &tool, at, cx), cx)
    });
    workspace.anchor_modal_at(at, corner_at(at, window));
}

/// A menu of the same kind that is open gives way to the next one instead of toggling.
pub fn close_open(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    if workspace.modal_is::<ChoiceMenu>() {
        workspace.dismiss_modal(window, cx);
    }
}

/// The corner of a menu that stays inside the window: it opens away from the nearest edges.
pub fn corner_at(at: Point<Pixels>, window: &Window) -> Corner {
    let size = window.viewport_size();
    match (at.x > size.width / 2., at.y > size.height / 2.) {
        (false, false) => Corner::TopLeft,
        (true, false) => Corner::TopRight,
        (false, true) => Corner::BottomLeft,
        (true, true) => Corner::BottomRight,
    }
}

fn window_tools(this: &WeakEntity<Workspace>, cx: &App) -> Vec<StripTool> {
    this.upgrade()
        .map(|workspace| tools(workspace.read(cx), &workspace, cx))
        .unwrap_or_default()
}

fn tool_rows(this: &WeakEntity<Workspace>, cx: &App) -> Vec<ChoiceRow> {
    let tools = window_tools(this, cx);
    let known = available(&tools);
    let layout = settings::panels(cx).tools;
    let hidden = layout.arrange(ToolZone::Hidden, &known);
    let mut rows: Vec<ChoiceRow> = tools
        .iter()
        .map(|tool| {
            let pinned = !hidden.iter().any(|id| *id == tool.id.as_ref());
            let zone = if pinned {
                ToolZone::Hidden
            } else {
                pinned_zone(tool.zone)
            };
            ChoiceRow {
                icon: Some(tool.icon.clone()),
                keys: tool.keys.clone(),
                pinned: Some((pinned, place(this, tool.id.clone(), zone))),
                ..ChoiceRow::new(tool.label.clone(), tool.run.clone())
            }
        })
        .collect();
    rows.push(ChoiceRow {
        icon: Some(IconName::Refresh.path().into()),
        divided: true,
        stays: true,
        ..ChoiceRow::new(
            tr("Restore Panel Layout"),
            Rc::new(|_: &mut Window, cx: &mut App| restore_layout(cx)),
        )
    });
    rows
}

fn place_rows(
    this: &WeakEntity<Workspace>,
    tool: &StripTool,
    at: Point<Pixels>,
    cx: &App,
) -> Vec<ChoiceRow> {
    let layout = settings::panels(cx).tools;
    let now = layout.placed(&tool.id).unwrap_or(tool.zone);
    let mut rows: Vec<ChoiceRow> = [
        (ToolZone::LeftTop, tr("Top Left")),
        (ToolZone::LeftBottom, tr("Bottom Left")),
        (ToolZone::RightTop, tr("Top Right")),
        (ToolZone::RightBottom, tr("Bottom Right")),
    ]
    .into_iter()
    .map(|(zone, label)| ChoiceRow {
        checked: Some(zone == now),
        ..ChoiceRow::new(label, place(this, tool.id.clone(), zone))
    })
    .collect();
    rows.push(ChoiceRow {
        icon: Some(IconName::Hidden.path().into()),
        divided: true,
        ..ChoiceRow::new(
            tr("Hide from the Strip"),
            place(this, tool.id.clone(), ToolZone::Hidden),
        )
    });
    let this = this.clone();
    rows.push(ChoiceRow {
        icon: Some(IconName::More.path().into()),
        ..ChoiceRow::new(
            tr("All Tools"),
            Rc::new(move |window: &mut Window, cx: &mut App| {
                this.update(cx, |workspace, cx| {
                    open_all_tools(workspace, at, window, cx)
                })
                .ok();
            }),
        )
    });
    rows
}

/// Moves the tool to the end of `zone`; where it is already, it stays. A tool put on a strip brings
/// the strips back.
fn place(this: &WeakEntity<Workspace>, id: SharedString, zone: ToolZone) -> Choose {
    let this = this.clone();
    Rc::new(move |_, cx| {
        let known = available(&window_tools(&this, cx));
        settings::update_panels(cx, |panels| {
            if !panels
                .tools
                .arrange(zone, &known)
                .iter()
                .any(|shown| *shown == id.as_ref())
            {
                panels.tools.place(&id, zone, None, &known);
            }
            panels.strips |= zone != ToolZone::Hidden;
        });
    })
}

/// Every tool, strip and item of the status bar where it stands by default.
pub fn restore_layout(cx: &mut App) {
    settings::update_panels(cx, |panels| *panels = panels.restored());
}
