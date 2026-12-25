use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use flux_flow::Flow;
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Context, Div, EntityId, Focusable, MouseButton, Pixels, Stateful, Window,
    canvas, div, px,
};

use crate::ui::editor::{
    Cancel, DeleteSelected, DuplicateSelected, FlowsView, PanelLayout, PickerConfirm, PickerDown,
    PickerUp, Redo, ResolvedTrace, Undo, pulse_height,
};
use flux_base::components as ui;
use flux_base::motion;
use flux_base::settings::UiStyle;
use flux_base::theme::{self, Theme, UiColors};

/// Keeps `cell` at the bounds of the element it fills; a change draws `view` once more.
pub(in crate::ui) fn measure(cell: Rc<Cell<Bounds<Pixels>>>, view: EntityId) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if cell.replace(bounds) != bounds {
                window.on_next_frame(move |_, cx| cx.notify(view));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .size_full()
}

impl FlowsView {
    /// The islands' arrangement for the window's size as last measured.
    pub(in crate::ui) fn panel_layout(&self, cx: &gpui::App) -> PanelLayout {
        PanelLayout::new(
            f32::from(self.root_bounds.get().size.width),
            ui::metrics(cx).gap,
            self.left_menu_open,
            self.right_panel_open(),
        )
    }

    /// The Pulse's height for the window's size as last measured.
    pub(in crate::ui) fn pulse_height(&self) -> f32 {
        pulse_height(
            self.pulse_height,
            f32::from(self.root_bounds.get().size.height),
        )
    }

    /// Runs the wires' animation only while a run goes and motion is allowed.
    fn sync_pulse_ticker(&mut self, running: bool, cx: &mut Context<Self>) {
        if !running || !motion::enabled() {
            if self.pulse_ticker.take().is_some() {
                self.pulse_phase = 0.0;
            }
            return;
        }
        if self.pulse_ticker.is_some() {
            return;
        }
        self.pulse_ticker = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                let shown = this.update(cx, |this, cx| {
                    this.pulse_phase = (this.pulse_phase + 33.0 / 500.0).fract();
                    cx.notify();
                });
                if shown.is_err() {
                    break;
                }
            }
        }));
    }

    /// A side island `width` wide, `share` of it open: it slides out from the window's edge, its
    /// content as wide as ever.
    fn side_island(
        &self,
        island: Div,
        width: f32,
        share: f32,
        over: bool,
        on_left: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let gap = ui::metrics(cx).gap;
        let ui = Theme::ui(cx);
        let island = island
            .occlude()
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(width))
            .map(|island| match (on_left, over) {
                (true, true) => island.left(px((share - 1.) * width)),
                (true, false) => island.right(px(gap)),
                (false, true) => island.right(px((share - 1.) * width)),
                (false, false) => island.left(px(gap)),
            })
            .when(over, |island| {
                island.bg(ui.elevated).shadow(ui::popover_shadow(ui))
            })
            .opacity(share);
        if over {
            return island.into_any_element();
        }
        div()
            .relative()
            .flex_none()
            .h_full()
            .w(px((width + gap) * share))
            // Clipped only on the way: a clip would cut the island's shadow.
            .when(share < 1., |slot| slot.overflow_hidden())
            .child(island)
            .into_any_element()
    }

    /// The middle island: the header, the canvas with what floats over it.
    fn render_stage(
        &mut self,
        flow: Option<&Flow>,
        trace: Option<&ResolvedTrace>,
        layout: PanelLayout,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let style = ui::style(cx);
        let has_flow = flow.is_some();
        ui::island(ui, style)
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(self.render_header(flow, layout, ui, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .when(style == UiStyle::Islands, |canvas| {
                        canvas.rounded_b(px(ui::RADIUS_LG - 1.))
                    })
                    .child(self.render_canvas_stage(flow, trace, ui, cx))
                    .children(self.render_over_canvas(flow, ui, cx))
                    .child(self.render_dock(has_flow, layout, ui, cx))
                    .children(self.render_block_picker(ui, cx)),
            )
    }

    /// The window's actions: the keys of the canvas, of the lists and of the menus.
    fn canvas_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &Undo, window, cx| {
            if !this.is_any_text_input_focused(window, cx) {
                this.undo(cx);
            }
        }))
        .on_action(cx.listener(|this, _: &Redo, window, cx| {
            if !this.is_any_text_input_focused(window, cx) {
                this.redo(cx);
            }
        }))
        .on_action(cx.listener(|this, _: &DeleteSelected, window, cx| {
            if this.is_any_text_input_focused(window, cx) {
                return;
            }
            if this.selected_zone.is_some() {
                this.ungroup(cx);
            } else if this.multi_selection.len() >= 2 {
                this.delete_selected_nodes(cx);
            } else if let Some(node) = this.selected_node.clone() {
                this.delete_node_by_id(node, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &DuplicateSelected, window, cx| {
            if !this.is_any_text_input_focused(window, cx)
                && let Some(node) = this.selected_node.clone()
            {
                this.duplicate_node_by_id(node, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &Cancel, window, cx| this.on_cancel(window, cx)))
    }

    /// The keys of an open list: the block picker, the chats to choose from, the builder's start.
    fn picker_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &PickerUp, _, cx| {
            if this.target_picker.is_some() {
                this.target_picker_step(false, cx);
            } else if this.picker_open {
                this.picker_selected = this.picker_selected.saturating_sub(1);
                this.picker_needs_scroll.set(true);
                cx.notify();
            }
        }))
        .on_action(cx.listener(|this, _: &PickerDown, _, cx| {
            if this.target_picker.is_some() {
                this.target_picker_step(true, cx);
            } else if this.picker_open {
                let count = this.filtered_picker_ids(cx).len();
                if count > 0 {
                    this.picker_selected = (this.picker_selected + 1).min(count - 1);
                    this.picker_needs_scroll.set(true);
                }
                cx.notify();
            }
        }))
        .on_action(cx.listener(|this, _: &PickerConfirm, window, cx| {
            if this.target_picker.is_some() {
                this.target_picker_confirm(window, cx);
            } else if this.picker_open {
                this.confirm_picker_selection(cx);
                window.focus(&this.focus_handle);
            } else if this.ai_builder_input.focus_handle(cx).is_focused(window) {
                this.submit_ai_builder(window, cx);
            }
        }))
    }

    /// Esc: the topmost thing goes, one at a time.
    fn on_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.target_picker.is_some() {
            self.close_target_picker(window, cx);
        } else if self.issues_open {
            self.issues_open = false;
            cx.notify();
        } else if self.picker_open {
            self.close_block_picker(window, cx);
        } else if self.step_chat.is_some() {
            self.close_step_chat(window, cx);
        } else if self.builder_visible() {
            self.close_ai_builder(window, cx);
        } else if self.interaction.is_some() {
            self.interaction = None;
            cx.notify();
        } else if self.clear_canvas_selection(cx) {
            window.focus(&self.focus_handle);
        } else if self.inspector_open {
            self.close_inspector_commit(cx);
            window.focus(&self.focus_handle);
        }
    }

    fn key_context(&self) -> &'static str {
        let listing = self.picker_open
            || self.target_picker.is_some()
            || (self.builder_visible()
                && self.step_chat.is_none()
                && self.visible_builder().is_none());
        if listing {
            "FlowsPicker"
        } else {
            "FlowsCanvas"
        }
    }
}

impl Render for FlowsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        if self.needs_canvas_focus {
            self.needs_canvas_focus = false;
            window.focus(&self.focus_handle);
        }
        self.pulse_resizing &= cx.has_active_drag();
        self.prune_builder_chats(cx);
        let flow = self.current_flow(cx);
        let layout = self.panel_layout(cx);
        let gap = ui::metrics(cx).gap;

        let left_share = self.left_glide.sample(layout.left, window);
        let pulse_share = self.pulse_glide.sample(self.pulse_open, window);
        let right_share = self.right_glide.sample(layout.right, window);
        if layout.right {
            self.right_is_builder = self.builder_visible();
        } else if right_share <= 0. {
            self.leaving_inspector_node = None;
        }
        self.settle_camera(flow.as_ref(), layout.right, right_share, window, cx);

        let trace = flow.as_ref().and_then(|f| self.resolve_trace(f, cx));
        self.sync_pulse_ticker(trace.as_ref().is_some_and(|t| t.running), cx);

        let left = (left_share > 0.).then(|| {
            let island = self.render_left_island(flow.as_ref(), ui, cx);
            let island = self.side_island(
                island,
                layout.left_width,
                left_share,
                layout.left_over,
                true,
                cx,
            );
            settled(island, layout.left)
        });
        let right = (right_share > 0.).then(|| {
            let island = self.render_right_island(flow.as_ref(), trace.as_ref(), ui, cx);
            let island = self.side_island(
                island,
                layout.right_width,
                right_share,
                layout.right_over,
                false,
                cx,
            );
            settled(island, layout.right)
        });
        let stage = self.render_stage(flow.as_ref(), trace.as_ref(), layout, ui, cx);
        let pulse = (pulse_share > 0.).then(|| {
            let height = self.pulse_height();
            let island = self.render_pulse(trace.is_some(), layout, ui, cx);
            let slot = div()
                .relative()
                .flex_none()
                .w_full()
                .h(px((height + gap) * pulse_share))
                .opacity(pulse_share)
                .when(pulse_share < 1., |slot| slot.overflow_hidden())
                .child(
                    island
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(gap))
                        .h(px(height)),
                );
            settled(slot.into_any_element(), self.pulse_open)
        });
        // Islands over the canvas are drawn after it.
        let (left_over, left_beside) = if layout.left_over {
            (left, None)
        } else {
            (None, left)
        };
        let (right_over, right_beside) = if layout.right_over {
            (right, None)
        } else {
            (None, right)
        };

        div()
            .id("flows-view")
            .key_context(self.key_context())
            .track_focus(&self.focus_handle)
            .map(|root| Self::canvas_actions(root, cx))
            .map(|root| Self::picker_actions(root, cx))
            .map(|root| Self::list_actions(root, cx))
            .map(|root| Self::builder_agent_actions(root, cx))
            .map(|root| Self::group_actions(root, cx))
            .on_mouse_move(cx.listener(Self::on_view_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_view_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_view_mouse_up))
            .relative()
            .size_full()
            .flex()
            .font_family(theme::ui_font())
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.foreground)
            .child(measure(self.root_bounds.clone(), cx.entity_id()))
            .children(left_beside)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(stage)
                    .children(pulse),
            )
            .children(right_beside)
            .children(left_over)
            .children(right_over)
            .children(self.render_target_picker(ui, cx))
            .children(self.render_catalog_drag_ghost(ui))
            .child(self.render_list_menu())
            .children(self.render_rename_dialog(ui, cx))
    }
}

/// An island on its way out takes no clicks.
fn settled(island: AnyElement, open: bool) -> AnyElement {
    if open {
        island
    } else {
        motion::inert(island).into_any_element()
    }
}
