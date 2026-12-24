//! The strip at the top of the panel: its name, the tabs, a new terminal, and what is done with the terminal in sight.

use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, Axis, Bounds, ClickEvent, Context, DragMoveEvent, FocusHandle,
    Focusable, FontWeight, Pixels, SharedString, Window, canvas, div, px,
};

use crate::actions::{Clear, HidePanel, NewTerminal, SplitDown, SplitRight};
use crate::api::DraggedTerminal;
use crate::model::fit;
use crate::model::tab_names::numbered;
use crate::ui::panel::{TAB_RADIUS, TerminalPanel, tab_face};
use flux_base::components as ui;
use flux_base::find_bar;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::tab_strip::Room;
use flux_base::theme::{Theme, UiColors};

const HEIGHT: f32 = 32.;

/// The panel's name and the tabs.
const TEXT: f32 = 12.;

/// The keys of a terminal's action for a tooltip, even while the focus is elsewhere.
fn keys(
    action: &dyn Action,
    terminal: &Option<FocusHandle>,
    window: &Window,
    cx: &App,
) -> Option<SharedString> {
    match terminal {
        Some(focus) => ui::shortcut_in(action, focus, window, cx),
        None => ui::shortcut_for(action, cx),
    }
}

impl TerminalPanel {
    pub(in crate::ui::panel) fn render_header(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let drop_index = self.drop_index.filter(|_| cx.has_active_drag());
        let tabs = self.render_tabs(drop_index, window, cx);
        // One tab needs no highlight. It is gray here: the accent is the editor's tab.
        let several = self.tabs.len() > 1;
        let highlight = self.tab_strip.highlight(
            self.active_group()
                .filter(|_| several)
                .map(|group| group.entity_id()),
            drop_index,
            TAB_RADIUS,
            UiColors {
                accent_soft: ui.pressed,
                ..ui
            },
        );
        let name = div()
            .flex_none()
            .pl(px(14.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon(IconName::Terminal, ui.text_muted).size(px(15.)))
            .when(fit::shows_name(self.header_width.get()), |name| {
                name.child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ui.foreground)
                        .child(tr("Terminal")),
                )
            });
        // The tabs take what they need and scroll when they don't fit; "+" follows them, the
        // free space after it also takes a dropped tab (to the end).
        let strip = div()
            .id("terminal-tabs")
            .flex_initial()
            .min_w_0()
            .h_full()
            .ml(px(6.))
            .flex()
            .items_center()
            .gap(px(2.))
            .overflow_x_scroll()
            .track_scroll(&self.tab_scroll)
            .children(tabs)
            .children(self.tab_strip.ghosts(window));
        let new_terminal = ui::icon_button("terminal-new", IconName::Plus, ui)
            .tooltip(ui::tooltip(
                tr("New Terminal"),
                ui::shortcut_for(&NewTerminal, cx),
            ))
            .on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.new_terminal(window, cx)),
            );
        let tail = div()
            .id("terminal-tabs-tail")
            .flex_1()
            .h_full()
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedTerminal>, _, cx| {
                    this.drag_over_tail(event, cx)
                }),
            );
        div()
            .id("terminal-header")
            .relative()
            .flex_none()
            .h(px(HEIGHT))
            .pr(px(6.))
            .flex()
            .items_center()
            .text_size(px(TEXT))
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedTerminal>, _, cx| {
                    this.drag_over_header(event, cx)
                }),
            )
            .on_drop(cx.listener(|this, dragged: &DraggedTerminal, window, cx| {
                this.drop_tab(dragged, window, cx)
            }))
            .child(self.measure_header(cx))
            .child(highlight)
            .child(name)
            .child(strip)
            .child(new_terminal)
            .child(tail)
            .children(self.render_tools(window, cx))
    }

    /// Notes the header's width. A new one draws the panel once more, with the active tab in sight.
    fn measure_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (width, panel) = (self.header_width.clone(), cx.weak_entity());
        let measure = move |bounds: Bounds<Pixels>, _: &mut Window, cx: &mut App| {
            let now = f32::from(bounds.size.width);
            if width.replace(now) == now {
                return;
            }
            let panel = panel.clone();
            cx.defer(move |cx| {
                let shown = panel.update(cx, |this, cx| {
                    this.tab_scroll.scroll_to_item(this.active);
                    cx.notify();
                });
                shown.ok();
            });
        };
        canvas(measure, |_, _, _, _| {}).absolute().inset_0()
    }

    /// One element per tab (the scroll handle counts them): it glides and pops in, and the tabs part where a dragged
    /// one would land.
    fn render_tabs(
        &self,
        drop_index: Option<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        let titles: Vec<SharedString> = self
            .tabs
            .iter()
            .map(|tab| tab.group.read(cx).title(cx))
            .collect();
        let titles = numbered(&titles);
        let faces = self
            .tabs
            .iter()
            .zip(&titles)
            .enumerate()
            .map(|(index, (tab, title))| {
                let running = tab.group.read(cx).is_running(cx);
                let face = tab_face(title, running, index == self.active, ui);
                (tab.group.entity_id(), face)
            })
            .collect();
        self.tab_strip.prepare(faces, window);
        let count = self.tabs.len();
        self.tabs
            .iter()
            .zip(titles)
            .enumerate()
            .map(|(index, (tab, title))| {
                let element = self.render_tab(index, tab, title, cx);
                let room = Room::at(index, count, drop_index);
                self.tab_strip.tab(tab.group.entity_id(), room, element)
            })
            .collect()
    }

    /// The buttons on the right: for the terminal in sight, and the one that hides the panel.
    fn render_tools(&self, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        let terminal = self.active_group().map(|group| group.focus_handle(cx));
        let button =
            |id: &'static str, name: IconName, label: &'static str, action: &dyn Action| {
                ui::icon_button(id, name, ui)
                    .tooltip(ui::tooltip(label, keys(action, &terminal, window, cx)))
            };
        let hide = button(
            "terminal-hide",
            IconName::Close,
            tr("Hide Panel"),
            &HidePanel,
        )
        .on_click(|_, window, cx| window.dispatch_action(HidePanel.boxed_clone(), cx));
        if terminal.is_none() {
            return vec![hide.into_any_element()];
        }
        let find = button(
            "terminal-find",
            IconName::Search,
            tr("Find in Output"),
            &find_bar::Deploy,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            if let Some(group) = this.active_group() {
                let view = group.read(cx).active_view();
                view.update(cx, |view, cx| crate::ui::search::deploy(view, window, cx));
            }
        }));
        let clear = button("terminal-clear", IconName::Trash, tr("Clear"), &Clear).on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| {
                if let Some(group) = this.active_group() {
                    let view = group.read(cx).active_view();
                    view.update(cx, |view, cx| view.clear(cx));
                    window.focus(&view.focus_handle(cx));
                }
            }),
        );
        let split = |button: gpui::Stateful<gpui::Div>, axis: Axis| {
            button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if let Some(group) = this.active_group() {
                    group.update(cx, |group, cx| group.split(axis, window, cx));
                }
            }))
        };
        let right = button(
            "terminal-split-right",
            IconName::SplitRight,
            tr("Split Right"),
            &SplitRight,
        );
        let down = button(
            "terminal-split-down",
            IconName::SplitDown,
            tr("Split Down"),
            &SplitDown,
        );
        let mut tools = vec![find.into_any_element()];
        if fit::shows_splits(self.header_width.get()) {
            tools.push(split(right, Axis::Horizontal).into_any_element());
            tools.push(split(down, Axis::Vertical).into_any_element());
        }
        tools.extend([clear.into_any_element(), hide.into_any_element()]);
        tools
    }
}
