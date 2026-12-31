use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, Context, ElementId, MouseButton, MouseDownEvent, SharedString, div, px};

use crate::base::components::{self as ui, Metrics, RADIUS_SM};
use crate::base::icons::{IconName, icon_at};
use crate::base::motion::{self, TransitionExt};
use crate::base::theme::{Theme, UiColors};
use crate::frame::ui::launchpad::{
    ChoiceMenu, DraggedTool, StripTool, open_all_tools, open_tool_menu,
};
use crate::i18n::tr;
use crate::workspace::Workspace;

/// The hover group of a button: its icon brightens with it.
const GROUP: &str = "strip-button";

/// A tool's button: the icon, on the accent while the tool's window is open, a count or a dot in
/// the corner. It drags to another place; the right button opens its menu.
pub(in crate::frame::ui::launchpad) fn tool_button(
    tool: StripTool,
    cx: &Context<Workspace>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let metrics = ui::metrics(cx);
    let StripTool {
        id,
        label,
        icon,
        keys,
        open,
        badge,
        alarm,
        dot,
        run,
        ..
    } = tool;
    let part = |name: &'static str| ElementId::NamedChild(Box::new(id.clone().into()), name.into());
    let dragged = DraggedTool {
        id: id.clone(),
        icon: icon.clone(),
    };
    let this = cx.weak_entity();
    let menu_id = id.clone();
    // On the accent of an open tool a dot of the same color would be lost.
    let dot = dot.map(|color| match open {
        true => ui.mark_on(color, ui.accent),
        false => color,
    });
    let button = frame(part("tool"), icon, open, metrics, ui)
        .tooltip(ui::tooltip(label, keys))
        .on_click(move |_, window, cx| run(window, cx))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |workspace, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                open_tool_menu(workspace, menu_id.clone(), event.position, window, cx)
            }),
        )
        .on_drag(dragged, move |dragged, _, _, cx| {
            this.update(cx, |workspace, cx| {
                workspace.strips.dragged = Some(dragged.id.clone());
                cx.notify();
            })
            .ok();
            cx.new(|_| dragged.clone())
        });
    div()
        .flex_none()
        .relative()
        .child(button)
        // Changes waiting for a commit, unread notifications.
        .child(count_badge(part("badge"), badge, alarm, ui))
        // An agent working or waiting for the user.
        .child(agent_dot(part("dot"), dot, ui))
        .into_any_element()
}

/// The "…" of the strips: every tool, on a strip or not.
pub fn more_button(cx: &Context<Workspace>) -> gpui::Stateful<gpui::Div> {
    let ui = Theme::ui(cx);
    let was_open = Rc::new(Cell::new(false));
    frame(
        "strip-more".into(),
        IconName::More.path().into(),
        false,
        ui::metrics(cx),
        ui,
    )
    .tooltip(ui::tooltip(tr("All Tools"), None))
    // As a macOS pop-up button: the menu opens on the press. A press while it is open only closes
    // it (the menu's own "click outside"): the capture phase sees it before it goes.
    .capture_any_mouse_down({
        let was_open = was_open.clone();
        cx.listener(move |workspace, _, _, _| was_open.set(workspace.modal_is::<ChoiceMenu>()))
    })
    .on_mouse_down(
        MouseButton::Left,
        cx.listener(move |workspace, event: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            if !was_open.get() {
                open_all_tools(workspace, event.position, window, cx)
            }
        }),
    )
}

/// A button of the strips. Its accent pad fades in as the window opens and out as it closes.
fn frame(
    id: ElementId,
    glyph: SharedString,
    open: bool,
    metrics: Metrics,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    let shown = if open { 1. } else { 0. };
    div()
        .id(id)
        .group(GROUP)
        .relative()
        .flex_none()
        .size(px(metrics.strip_button))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .when(!open, |button| {
            button.hover(move |style| style.bg(ui.hover))
        })
        .active(motion::press)
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(RADIUS_SM))
                .with_transition("pad", shown, motion::FADE, move |pad, shown| {
                    pad.bg(ui.accent.opacity(shown))
                }),
        )
        .child(
            icon_at(glyph, ui.text_muted)
                .size(px(metrics.strip_icon))
                .id("icon")
                .when(!open, |icon| {
                    icon.group_hover(GROUP, move |style| style.text_color(ui.foreground))
                })
                .with_transition(
                    "icon-color",
                    if open { ui.on_accent } else { ui.text_muted },
                    motion::FADE,
                    |icon, color| icon.text_color(color),
                ),
        )
}

/// A count in a button's corner. It bumps as it comes and grows (`crate::base::badge`): drawn
/// empty while there is none, it keeps its count.
fn count_badge(
    id: ElementId,
    badge: Option<(usize, String)>,
    alarm: bool,
    ui: UiColors,
) -> impl IntoElement {
    let count = badge.as_ref().map_or(0, |(count, _)| *count);
    crate::base::badge::bump(
        id,
        count,
        match badge {
            Some((_, text)) => div()
                .absolute()
                .top(px(-3.))
                .right(px(-5.))
                .min_w(px(15.))
                .h(px(15.))
                .px(px(3.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                // Told from the accent pad of an open window.
                .border_1()
                .border_color(ui.frame)
                .bg(if alarm { ui.error } else { ui.accent })
                .text_size(px(crate::base::theme::TEXT_XS - 2.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(ui.on_accent)
                .child(text),
            None => div().absolute(),
        },
    )
}

/// The dot in a button's corner (an agent working or waiting for the user), drawn while there is
/// none, too: it grows in with a bounce, shrinks away quickly (`motion::EXIT`), and its color
/// crossfades as the sessions' state changes.
fn agent_dot(id: ElementId, color: Option<gpui::Hsla>, ui: UiColors) -> impl IntoElement {
    let shown = color.is_some();
    let dot = div()
        .size_full()
        .rounded(px(4.))
        .border_1()
        .border_color(ui.frame)
        .with_transition(
            "color",
            color.unwrap_or(gpui::transparent_black()),
            motion::FADE,
            |dot, color| dot.bg(color),
        );
    div()
        .absolute()
        .top(px(2.))
        .right(px(2.))
        .size(px(8.))
        .child(dot)
        .with_transition(
            id,
            if shown { 1. } else { 0. },
            if shown { motion::BOUNCE } else { motion::EXIT },
            |dot, size| {
                if size <= 0. {
                    return dot.opacity(0.);
                }
                dot.opacity(size.min(1.))
                    .transform_scale(size)
                    .transform_origin(0.5, 0.5)
            },
        )
}
