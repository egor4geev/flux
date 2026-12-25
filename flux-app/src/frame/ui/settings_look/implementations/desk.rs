//! The window drawn as a scheme: the strips with the tools, the status bar with the indicators, the
//! trays with those that are hidden.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, DragMoveEvent, FocusHandle, FontWeight, Hsla,
    KeyDownEvent, Stateful, Window, div, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon, icon_at};
use crate::base::settings::{self, FirstPanel, PanelsSettings, ToolZone};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::ui::launchpad::{
    DropPlace, PlacedTool, StripShape, drop_place, indicator_name, zones,
};
use crate::frame::ui::settings_look::implementations::panels_params::indicators;
use crate::frame::ui::settings_look::implementations::tool_steps::known;
use crate::frame::ui::settings_look::{Desk, DeskDrop, DeskMark, PanelsView, SendTo};
use crate::i18n::{tr, trf};

const TITLE: f32 = 36.;

/// The least height of the strips; with many tools they are taller.
const WORK: f32 = 292.;

const RAIL: f32 = 50.;

const TOOL_WIDTH: f32 = 36.;

const TOOL_HEIGHT: f32 = 32.;

/// From the top of a tool to the top of the next one, and before the first one.
const PITCH: f32 = 34.;

const INSET: f32 = 3.;

/// The place an empty end of a strip shows.
const VACANT: f32 = 44.;

/// How much what is off (the strips, the bar) is dimmed.
const OFF: f32 = 0.45;

impl Desk {
    pub(in crate::frame::ui::settings_look) fn new(
        panels: PanelsSettings,
        tools: Vec<PlacedTool>,
    ) -> Self {
        let known = known(&tools);
        Self {
            panels,
            tools,
            known,
        }
    }

    /// The tools of a zone, in their order.
    fn at(&self, zone: ToolZone) -> Vec<DeskMark> {
        self.panels
            .tools
            .arrange(zone, &self.known)
            .iter()
            .filter_map(|id| self.tools.iter().find(|tool| tool.id.as_ref() == id))
            .map(|tool| DeskMark {
                id: tool.id.clone(),
                label: tool.label.clone(),
                icon: Some(tool.icon.clone()),
            })
            .collect()
    }

    fn shape(&self, right: bool, height: f32) -> StripShape {
        let (top, bottom) = zones(right);
        StripShape {
            height,
            inset: INSET,
            pitch: PITCH,
            top: self.at(top).len(),
            bottom: self.at(bottom).len(),
        }
    }

    /// The height both strips fit in.
    fn height(&self) -> f32 {
        [false, true]
            .map(|right| {
                let shape = self.shape(right, 0.);
                (shape.top + shape.bottom) as f32 * PITCH + 2. * INSET + VACANT
            })
            .into_iter()
            .fold(WORK, f32::max)
    }
}

/// What an indicator shows, for one that has something short to show in any file.
fn sample(id: &str) -> Option<String> {
    match id {
        "branch" => Some("feature/palette".to_string()),
        "server" => Some("rust-analyzer".to_string()),
        "memory" => Some(trf("{0} MB", &[&248])),
        "position" => Some("12:24".to_string()),
        "indent" => Some(trf("Spaces: {0}", &[&4])),
        "encoding" => Some("UTF-8".to_string()),
        "line_ending" => Some("LF".to_string()),
        "language" => Some("Rust".to_string()),
        _ => None,
    }
}

/// A dashed frame something may be dropped in.
fn vacant(lit: bool, ui: UiColors) -> Div {
    div()
        .rounded(px(ui::RADIUS_SM))
        .border_1()
        .border_dashed()
        .border_color(if lit { ui.accent } else { ui.input_border })
        .when(lit, |place| place.bg(ui.drop_target))
}

impl PanelsView {
    /// The scheme and the two trays under it.
    pub(in crate::frame::ui::settings_look) fn render_desk(
        &mut self,
        desk: &Desk,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let height = desk.height();
        let left = self.rail(desk, false, height, window, cx);
        let right = self.rail(desk, true, height, window, cx);
        let frame = Hsla { a: 1., ..ui.frame };
        let agents = desk.panels.first == FirstPanel::Agents && crate::agents::enabled(cx);
        let side = match (agents, desk.panels.console) {
            (true, true) => Some(tr("Agents")),
            (true, false) => None,
            (false, _) => Some(tr("Project")),
        };
        let part = |name: &'static str, color: Hsla| {
            div()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(ui::RADIUS_SM))
                .bg(color)
                .border_1()
                .border_color(ui.island_border)
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(name)
        };
        let middle = if agents { tr("Chat") } else { tr("Editor") };
        let work = div()
            .h(px(height))
            .flex()
            .gap(px(4.))
            .child(left)
            .children(side.map(|name| part(name, ui.island).flex_none().w(px(180.))))
            .child(part(middle, ui.editor).flex_1().min_w_0())
            .child(right);
        let scheme = div()
            .w_full()
            .px(px(4.))
            .pb(px(4.))
            .flex()
            .flex_col()
            .rounded(px(ui::RADIUS_LG))
            .bg(frame)
            .border_1()
            .border_color(ui.island_border)
            .child(title(desk.panels.title_button, ui))
            .child(work)
            .child(self.bar(desk, window, cx));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(scheme)
            .child(self.tool_tray(desk, window, cx))
            .child(self.status_tray(window, cx))
    }

    /// A strip: its tools at the top and at the bottom, a dashed place at an end without any.
    fn rail(
        &mut self,
        desk: &Desk,
        right: bool,
        height: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let (top, bottom) = zones(right);
        let shape = desk.shape(right, height);
        let landing = match self.drop {
            Some(DeskDrop::Tool(place)) if [top, bottom].contains(&place.zone) => Some(place),
            _ => None,
        };
        let mut column = |zone, cx: &mut Context<Self>| -> Vec<AnyElement> {
            desk.at(zone)
                .into_iter()
                .map(|mark| {
                    self.tool(mark, true, window, cx)
                        .w(px(TOOL_WIDTH))
                        .h(px(TOOL_HEIGHT))
                        .justify_center()
                        .into_any_element()
                })
                .collect()
        };
        let first = column(top, cx);
        let last = column(bottom, cx);
        let group = |tools: Vec<AnyElement>| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(PITCH - TOOL_HEIGHT))
                .children(tools)
        };
        div()
            .id(if right { "desk-right" } else { "desk-left" })
            .relative()
            .flex_none()
            .w(px(RAIL))
            .h(px(height))
            .py(px(INSET))
            .flex()
            .flex_col()
            .justify_between()
            .when(!desk.panels.strips, |rail| rail.opacity(OFF))
            .children(empty_ends(shape, top, landing, ui))
            .child(group(first))
            .child(group(last))
            .children(landing.and_then(|place| marker(place, shape, top, ui)))
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<DeskMark>, _, cx| {
                    if !event.drag(cx).is_tool() {
                        return;
                    }
                    let y = f32::from(event.event.position.y - event.bounds.top());
                    let over = event.bounds.contains(&event.event.position);
                    let place = over.then(|| DeskDrop::Tool(drop_place(y, shape, right)));
                    let ours = matches!(
                        this.drop,
                        Some(DeskDrop::Tool(place)) if [top, bottom].contains(&place.zone)
                    );
                    this.land(place, ours, cx);
                }),
            )
            .on_drop(
                cx.listener(|this, mark: &DeskMark, window, cx| this.dropped(mark, window, cx)),
            )
    }

    /// What is dragged is over `place` now; a place it has just left goes only if it is still `ours`.
    fn land(&mut self, place: Option<DeskDrop>, ours: bool, cx: &mut Context<Self>) {
        if place != self.drop && (place.is_some() || ours) {
            self.drop = place;
            cx.notify();
        }
    }

    /// A tray or the bar as a place to drop: `place` is what a mark over it lands on.
    fn receiving(area: Stateful<Div>, place: DeskDrop, cx: &mut Context<Self>) -> Stateful<Div> {
        let of_tools = matches!(place, DeskDrop::Tool(_));
        area.on_drag_move(
            cx.listener(move |this, event: &DragMoveEvent<DeskMark>, _, cx| {
                if event.drag(cx).is_tool() != of_tools {
                    return;
                }
                let over = event.bounds.contains(&event.event.position);
                this.land(over.then_some(place), this.drop == Some(place), cx);
            }),
        )
        .on_drop(cx.listener(|this, mark: &DeskMark, window, cx| this.dropped(mark, window, cx)))
    }

    fn focus_of(&mut self, mark: &DeskMark, cx: &mut App) -> FocusHandle {
        self.focuses
            .entry(mark.key())
            .or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true))
            .clone()
    }

    /// What tools and indicators have in common: the focus, the frame, the way they are dragged.
    fn mark(&mut self, mark: &DeskMark, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let focus = self.focus_of(mark, cx);
        let focused = focus.is_focused(window);
        let dragged = self.dragged.as_ref() == Some(&mark.key());
        let view = cx.weak_entity();
        div()
            .id(mark.key())
            .track_focus(&focus)
            .flex_none()
            .flex()
            .items_center()
            .rounded(px(ui::RADIUS_SM))
            .border_1()
            .border_color(gpui::transparent_black())
            .cursor_grab()
            .hover(move |mark| mark.bg(ui.hover))
            .active(move |mark| mark.bg(ui.pressed))
            // The keys move it: it shows that it has them, the mouse brought them or not.
            .when(focused, |mark| {
                mark.border_color(ui.focus_border).bg(ui.accent_soft)
            })
            .when(dragged, |mark| mark.opacity(0.35))
            .on_drag(mark.clone(), move |mark, _, _, cx| {
                let key = mark.key();
                view.update(cx, |this, cx| {
                    this.dragged = Some(key);
                    cx.notify();
                })
                .ok();
                cx.new(|_| mark.clone())
            })
    }

    /// A tool: the icon on a strip, the icon with the name in the tray.
    fn tool(
        &mut self,
        mark: DeskMark,
        on_strip: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let glyph = mark
            .icon
            .clone()
            .map(|path| icon_at(path, ui.text_soft).size(px(16.)));
        let label = mark.label.clone();
        let button = self
            .mark(&mark, window, cx)
            .children(glyph)
            .on_key_down({
                let id = mark.id.clone();
                cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    if this.step(&id, event, cx) {
                        cx.stop_propagation();
                    }
                })
            })
            .on_action({
                let id = mark.id.clone();
                cx.listener(move |this, SendTo(index): &SendTo, _, cx| {
                    if let Some(zone) = ToolZone::ALL.get(*index) {
                        this.send(&id, *zone, cx);
                    }
                })
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.open_menu(&mark, event.position(), window, cx)
            }));
        match on_strip {
            true => button.tooltip(ui::tooltip(label, None)),
            false => chip(button, ui).child(label),
        }
    }

    /// The line at the bottom with the indicators that are shown.
    fn bar(&mut self, desk: &Desk, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let marks: Vec<AnyElement> = indicators()
            .filter(|item| settings::status_shown(item.id, cx))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|item| self.indicator(item.id, true, window, cx))
            .collect();
        let lit = self.drop == Some(DeskDrop::Status(true));
        let bar = div()
            .id("desk-bar")
            .mt(px(4.))
            .min_h(px(38.))
            .px(px(8.))
            .py(px(4.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(2.))
            .rounded(px(ui::RADIUS_SM))
            .border_1()
            .border_dashed()
            .border_color(if lit {
                ui.accent
            } else {
                gpui::transparent_black()
            })
            .when(lit, |bar| bar.bg(ui.drop_target))
            .when(!desk.panels.status_bar, |bar| bar.opacity(OFF))
            .when(marks.is_empty(), |bar| {
                bar.child(quiet(
                    tr("No indicators: drag them here from the tray."),
                    ui,
                ))
            })
            .children(marks);
        Self::receiving(bar, DeskDrop::Status(true), cx)
    }

    fn indicator(
        &mut self,
        id: &'static str,
        on_bar: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let name = indicator_name(id);
        let mark = DeskMark {
            id: id.into(),
            label: name.into(),
            icon: None,
        };
        let button = self
            .mark(&mark, window, cx)
            .on_key_down(cx.listener(move |_, event: &KeyDownEvent, _, cx| {
                let key = event.keystroke.key.as_str();
                if on_bar && matches!(key, "backspace" | "delete") {
                    show_indicator(id, false, cx);
                    cx.stop_propagation();
                }
            }))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                show_indicator(id, !on_bar, cx);
            }));
        if on_bar {
            let hint = trf("{0} — a click hides it", &[&name]);
            return button
                .h(px(28.))
                .px(px(8.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .tooltip(ui::tooltip(hint, None))
                .child(sample(id).unwrap_or(name.to_string()))
                .into_any_element();
        }
        chip(button, ui)
            .tooltip(ui::tooltip(tr("A click brings it back"), None))
            .child(name)
            .into_any_element()
    }

    fn tool_tray(&mut self, desk: &Desk, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let marks: Vec<AnyElement> = desk
            .at(ToolZone::Hidden)
            .into_iter()
            .map(|mark| self.tool(mark, false, window, cx).into_any_element())
            .collect();
        let place = DeskDrop::Tool(DropPlace {
            zone: ToolZone::Hidden,
            index: marks.len(),
        });
        let tray = self.tray(
            "tray-tools",
            tr("Hidden tools"),
            marks,
            place,
            Theme::ui(cx),
        );
        Self::receiving(tray, place, cx)
    }

    fn status_tray(&mut self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let marks: Vec<AnyElement> = indicators()
            .filter(|item| !settings::status_shown(item.id, cx))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|item| self.indicator(item.id, false, window, cx))
            .collect();
        let place = DeskDrop::Status(false);
        let name = tr("Hidden indicators");
        let tray = self.tray("tray-status", name, marks, place, Theme::ui(cx));
        Self::receiving(tray, place, cx)
    }

    fn tray(
        &self,
        id: &'static str,
        name: &'static str,
        marks: Vec<AnyElement>,
        place: DeskDrop,
        ui: UiColors,
    ) -> Stateful<Div> {
        vacant(self.drop == Some(place), ui)
            .rounded(px(ui::RADIUS_MD))
            .id(id)
            .min_h(px(44.))
            .px(px(12.))
            .py(px(6.))
            .flex()
            .items_start()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .w(px(150.))
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(name),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .when(marks.is_empty(), |marks| {
                        marks.child(quiet(tr("Nothing is hidden"), ui))
                    })
                    .children(marks),
            )
    }
}

/// The dashed places at the ends of a strip that have no tools; the one something would land in is lit.
fn empty_ends(
    shape: StripShape,
    top: ToolZone,
    landing: Option<DropPlace>,
    ui: UiColors,
) -> Vec<Div> {
    let lit = |at_top: bool| landing.is_some_and(|place| (place.zone == top) == at_top);
    // Two empty ends share the strip.
    let share = if shape.top + shape.bottom == 0 {
        (shape.height - 3. * INSET) / 2.
    } else {
        VACANT - 6.
    };
    let place = |at_top| {
        vacant(lit(at_top), ui)
            .absolute()
            .left(px(5.))
            .right(px(5.))
            .h(px(share))
    };
    let first = (shape.top == 0).then(|| place(true).top(px(INSET)));
    let last = (shape.bottom == 0).then(|| place(false).bottom(px(INSET)));
    first.into_iter().chain(last).collect()
}

/// The line between the tools something would land among; an empty end lights up instead.
fn marker(place: DropPlace, shape: StripShape, top: ToolZone, ui: UiColors) -> Option<Div> {
    let (count, start) = if place.zone == top {
        (shape.top, INSET)
    } else {
        let start = shape.height - INSET - shape.bottom as f32 * PITCH;
        (shape.bottom, start)
    };
    let y = start + place.index as f32 * PITCH - 2.;
    (count > 0).then(|| {
        div()
            .absolute()
            .top(px(y))
            .left(px(7.))
            .right(px(7.))
            .h(px(2.))
            .rounded(px(1.))
            .bg(ui.accent)
    })
}

pub(in crate::frame::ui::settings_look) fn show_indicator(id: &str, shown: bool, cx: &mut App) {
    settings::set_status_shown(id, shown, cx);
    // One put on the bar brings the bar back, as a tool does the strips.
    if shown && !settings::panels(cx).status_bar {
        settings::update_panels(cx, |panels| panels.status_bar = true);
    }
    cx.refresh_windows();
}

/// A mark in a tray: with a frame and its name.
fn chip(mark: Stateful<Div>, ui: UiColors) -> Stateful<Div> {
    mark.h(px(28.))
        .px(px(8.))
        .gap_1p5()
        .bg(ui.island)
        .shadow_xs()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_soft)
}

fn quiet(text: &'static str, ui: UiColors) -> Div {
    div()
        .h(px(28.))
        .flex()
        .items_center()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.dim)
        .child(text)
}

fn title(button: bool, ui: UiColors) -> Div {
    let light = |color: Hsla| div().size(px(9.)).rounded(px(4.5)).bg(color);
    let small = |name| icon(name, ui.text_muted).size(px(15.));
    div()
        .h(px(TITLE))
        .px(px(12.))
        .flex()
        .items_center()
        .gap_2()
        .children(cfg!(target_os = "macos").then(|| {
            div()
                .flex()
                .gap(px(7.))
                .mr(px(6.))
                .child(light(ui.red))
                .child(light(ui.amber))
                .child(light(ui.green))
        }))
        .child(icon(IconName::Logo, ui.accent).size(px(15.)))
        .child(
            div()
                .text_size(px(theme::TEXT_SM + 0.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui.text_soft)
                .child("prism"),
        )
        .child(div().flex_1())
        .children(button.then(|| small(IconName::Sidebar)))
        .child(small(IconName::Settings))
}
