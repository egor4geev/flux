//! A tab of the panel: the dot of a running command, the name, the bell or the ✕.

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, DragMoveEvent, MouseButton, MouseDownEvent, MouseUpEvent,
    SharedString, div, px,
};

use crate::api::{DraggedTerminal, TerminalPanelEvent};
use crate::ui::panel::{PanelTab, TerminalPanel};
use flux_base::components as ui;
use flux_base::icons::{IconName, icon};
use flux_base::tab_strip::{self, shorten};
use flux_base::theme::{Theme, UiColors};

const HEIGHT: f32 = 24.;

/// The corners of a tab and of the highlight behind it.
pub(in crate::ui::panel) const TAB_RADIUS: f32 = 7.;

/// A tab is no wider than this; its name is shortened in the middle.
const MAX_WIDTH: f32 = 180.;

const NAME_MAX_CHARS: usize = 20;

/// The box of the ✕ and of the bell.
const END: f32 = 15.;

/// Hover groups: a tab (its ✕ shows), the ✕.
const TAB_GROUP: &str = "terminal-tab";
const CLOSE_GROUP: &str = "terminal-tab-close";

/// The tab without its ✕: what is drawn of it also while it fades out closed.
fn shell(title: &str, running: bool, active: bool, ui: UiColors) -> Div {
    div()
        .flex_none()
        .h(px(HEIGHT))
        .max_w(px(MAX_WIDTH))
        .pl(px(9.))
        .pr(px(5.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_color(if active { ui.foreground } else { ui.text_muted })
        .children(running.then(|| {
            div()
                .flex_none()
                .size(px(6.))
                .rounded(px(3.))
                .bg(ui.success)
        }))
        .child(
            div()
                .whitespace_nowrap()
                .child(shorten(title, NAME_MAX_CHARS)),
        )
}

/// How a tab looks as a ghost when it closes (`flux_base::tab_strip::Face`).
pub(in crate::ui::panel) fn tab_face(
    title: &SharedString,
    running: bool,
    active: bool,
    ui: UiColors,
) -> tab_strip::Face {
    let title = title.clone();
    std::rc::Rc::new(move || shell(&title, running, active, ui).into_any_element())
}

impl TerminalPanel {
    pub(in crate::ui::panel) fn render_tab(
        &self,
        index: usize,
        tab: &PanelTab,
        title: SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let active = index == self.active;
        let group = tab.group.clone();
        let bell = !active && group.read(cx).has_bell();
        let running = group.read(cx).is_running(cx);
        let cwd = group.read(cx).cwd(cx).map(|cwd| tilde(&cwd));
        let tooltip = match cwd {
            Some(cwd) => format!("{title} · {cwd}"),
            None => title.to_string(),
        };
        let dragged = DraggedTerminal {
            group: group.clone(),
            title: title.clone(),
        };
        let (activate, middle_close, rename) = (group.clone(), group.clone(), group.clone());
        let several = self.tabs.len() > 1;
        shell(&title, running, active, ui)
            .id(("terminal-tab", group.entity_id()))
            .group(TAB_GROUP)
            .relative()
            .rounded(px(TAB_RADIUS))
            // The active tab's highlight is the strip's, gliding from tab to tab
            // (`TabStrip::highlight`).
            .when(!active, |tab| {
                tab.hover(|style| style.bg(ui.hover).text_color(ui.foreground))
            })
            .tooltip(ui::tooltip(tooltip, None))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    if let Some(index) = this.index_of(&activate) {
                        // The window takes the focus on a press nobody claimed.
                        window.prevent_default();
                        this.activate(index, window, cx)
                    }
                }),
            )
            .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    cx.emit(TerminalPanelEvent::Rename(rename.clone()));
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.secondary_click(index, event.position, window, cx)
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    this.close_tab(middle_close.clone(), window, cx)
                }),
            )
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .on_drag_move(cx.listener(
                move |this, event: &DragMoveEvent<DraggedTerminal>, _, cx| {
                    this.drag_over_tab(index, event, cx)
                },
            ))
            .child(self.render_tab_end(group, bell, active && several && !bell, cx))
            .into_any_element()
    }

    /// The end of a tab: the bell that rang behind it, or its ✕ — under the pointer always, `shown` without it.
    fn render_tab_end(
        &self,
        group: gpui::Entity<crate::TerminalGroup>,
        bell: bool,
        shown: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let close = div()
            .id("close")
            .group(CLOSE_GROUP)
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .hover(move |style| style.bg(ui.pressed))
            // Clicking ✕ must not activate the tab or start dragging it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.close_tab(group.clone(), window, cx)
            }))
            .child(
                icon(IconName::Close, ui.text_muted)
                    .size(px(10.))
                    .group_hover(CLOSE_GROUP, move |style| style.text_color(ui.foreground)),
            );
        let bell = bell.then(|| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .group_hover(TAB_GROUP, |style| style.opacity(0.))
                .child(icon(IconName::Bell, ui.warning).size(px(12.)))
        });
        div()
            .relative()
            .flex_none()
            .size(px(END))
            .children(bell)
            .child(tab_strip::close_reveal(close, shown, TAB_GROUP))
    }
}
