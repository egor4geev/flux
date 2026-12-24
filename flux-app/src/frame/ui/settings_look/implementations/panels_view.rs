use std::collections::HashMap;

use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Div, Entity, Focusable as _, IntoElement, KeyDownEvent, Pixels,
    Point, Render, SharedString, Window, div, px,
};

use crate::base::components as ui;
use crate::base::context_menu::ContextMenu;
use crate::base::contributions::Contributions;
use crate::base::params::{Param, ParamList, ParamRow, Section, column, grid, link, note};
use crate::base::settings::{self, PanelsSettings, ToolZone};
use crate::base::theme::{self, Theme};
use crate::frame::ui::launchpad::{move_tool, placed_tools, restore_layout, send_tool, zone_name};
use crate::frame::ui::settings_look::implementations::desk::show_indicator;
use crate::frame::ui::settings_look::implementations::panels_params::{
    MEMORY, STATUS, TOOL, indicators, memory_row,
};
use crate::frame::ui::settings_look::implementations::tool_steps::{
    dropped_before, known, stepped, zone_of,
};
use crate::frame::ui::settings_look::{
    Desk, DeskDrop, DeskMark, PanelsView, SendTo, ToolStep, panels_params,
};
use crate::i18n::tr;
use crate::plugins::PluginStore;

/// Narrower, the rows with the places and the indicators are in one column.
const NARROW: f32 = 900.;

impl PanelsView {
    pub(in crate::frame::ui) fn new(plugins: Entity<PluginStore>, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![
            // The windows of plugins come and go with them.
            cx.observe_global::<Contributions>(|_, cx| cx.notify()),
            cx.observe_global::<Theme>(|_, cx| cx.notify()),
            cx.observe(&plugins, |_, _, cx| cx.notify()),
        ];
        Self {
            plugins,
            focuses: HashMap::new(),
            dragged: None,
            drop: None,
            menu: None,
            _subscriptions: subscriptions,
        }
    }

    /// The page went out of sight: its menu goes too.
    pub(in crate::frame::ui) fn left(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    /// Lets go of what was dragged.
    pub(in crate::frame::ui::settings_look) fn dropped(
        &mut self,
        mark: &DeskMark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dragged = None;
        match self.drop.take() {
            Some(DeskDrop::Tool(place)) if mark.is_tool() => {
                let known = known(&placed_tools(self.plugins.read(cx), cx));
                let layout = settings::panels(cx).tools;
                let before = dropped_before(&mark.id, place.zone, place.index, &layout, &known);
                move_tool(&mark.id, place.zone, before.as_deref(), &known, cx);
            }
            Some(DeskDrop::Status(shown)) if !mark.is_tool() => {
                show_indicator(&mark.id, shown, cx);
            }
            _ => {}
        }
        // The keys go on from where it is now.
        if let Some(focus) = self.focuses.get(&mark.key()) {
            window.focus(focus);
        }
        cx.notify();
    }

    pub(in crate::frame::ui::settings_look) fn send(&self, id: &str, zone: ToolZone, cx: &mut App) {
        let known = known(&placed_tools(self.plugins.read(cx), cx));
        send_tool(id, zone, &known, cx);
    }

    /// A key pressed on a tool; whether it is one of the scheme's.
    pub(in crate::frame::ui::settings_look) fn step(
        &self,
        id: &SharedString,
        event: &KeyDownEvent,
        cx: &mut App,
    ) -> bool {
        if event.keystroke.modifiers.modified() {
            return false;
        }
        let step = match event.keystroke.key.as_str() {
            "up" => ToolStep::Up,
            "down" => ToolStep::Down,
            "left" => ToolStep::ToLeft,
            "right" => ToolStep::ToRight,
            "backspace" | "delete" => ToolStep::Hide,
            _ => return false,
        };
        let known = known(&placed_tools(self.plugins.read(cx), cx));
        let layout = settings::panels(cx).tools;
        if let Some((zone, before)) = stepped(id, step, &layout, &known) {
            move_tool(id, zone, before.as_deref(), &known, cx);
        }
        true
    }

    /// The menu of the places, as the tool's own button on the strip has it.
    pub(in crate::frame::ui::settings_look) fn open_menu(
        &mut self,
        mark: &DeskMark,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The choice comes to the tool, which has the focus while the menu opens.
        if let Some(focus) = self.focuses.get(&mark.key()) {
            window.focus(focus);
        }
        let known = known(&placed_tools(self.plugins.read(cx), cx));
        let now = zone_of(&mark.id, &settings::panels(cx).tools, &known);
        let title = mark.label.clone();
        let menu = cx.new(|cx| {
            ToolZone::ALL.into_iter().enumerate().fold(
                ContextMenu::new(window, cx).title(title),
                |menu, (index, zone)| {
                    let menu = match zone {
                        ToolZone::Hidden => menu.separator(),
                        _ => menu,
                    };
                    let label = match zone == ToolZone::Hidden && zone != now {
                        true => tr("Hide from the Strip"),
                        false => zone_name(zone),
                    };
                    menu.check_entry(label, zone == now, SendTo(index))
                },
            )
        });
        window.focus(&menu.read(cx).focus_handle(cx));
        let closed = cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            this.menu = None;
            cx.notify();
        });
        self.menu = Some((menu, at, closed));
        cx.notify();
    }

    /// The keys of the scheme, and the way back to a new profile's panels.
    fn render_note(&self, cx: &Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let key = |sign: &str| ui::keys(sign, ui);
        div()
            .px(px(2.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(5.))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(tr("With the keyboard:"))
            .child(key("↑"))
            .child(key("↓"))
            .child(tr("change the order,"))
            .child(key("←"))
            .child(key("→"))
            .child(tr("— the side,"))
            .child(key("⌫"))
            .child(tr("hides."))
            .child(
                div().ml(px(6.)).child(
                    link("restore-panels", tr("Restore the panels"), ui)
                        .on_click(|_, _, cx| restore_layout(cx)),
                ),
            )
    }
}

/// Why a part of the scheme is dimmed.
fn off_note(panels: &PanelsSettings) -> Option<&'static str> {
    match (panels.strips, panels.status_bar) {
        (true, true) => None,
        (false, true) => Some(tr(
            "The strips are hidden. A tool put on one of them brings them back.",
        )),
        (true, false) => Some(tr(
            "The status bar is hidden. An indicator put on it brings it back.",
        )),
        (false, false) => Some(tr(
            "The strips and the status bar are hidden. What you put on them brings them back.",
        )),
    }
}

impl Render for PanelsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !cx.has_active_drag() {
            self.dragged = None;
            self.drop = None;
        }
        let ui = Theme::ui(cx);
        let plugins = self.plugins.read(cx);
        let params = panels_params(plugins, cx);
        let desk = Desk::new(settings::panels(cx), placed_tools(plugins, cx));
        let columns = if window.viewport_size().width < px(NARROW) {
            1
        } else {
            2
        };
        let mut rest = Vec::new();
        let mut tools = Vec::new();
        let mut status = Vec::new();
        for param in params {
            if param.id.starts_with(STATUS) {
                status.push(param);
            } else if param.id.starts_with(TOOL) {
                tools.push(param);
            } else {
                rest.push(param);
            }
        }
        let memory = indicators()
            .position(|item| item.id == MEMORY)
            .unwrap_or(status.len());
        status.insert(memory.min(status.len()), memory_row(cx));
        let rows = |heading: &'static str, params: Vec<Param>| {
            Section::new(heading).child(grid(params.into_iter().map(ParamRow::new), columns, ui))
        };
        let scheme = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(self.render_desk(&desk, window, cx))
            .children(off_note(&desk.panels).map(|text| note(text, ui)))
            .child(self.render_note(cx));
        column()
            .child(scheme)
            .child(ParamList::new(rest))
            .child(rows(tr("Places of the tools"), tools))
            .child(rows(tr("Status bar"), status))
            .child(ContextMenu::slot(
                "desk-menu",
                self.menu.as_ref().map(|(menu, at, _)| (menu, *at)),
            ))
    }
}
