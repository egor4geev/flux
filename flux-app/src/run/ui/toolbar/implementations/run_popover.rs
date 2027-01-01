use flux_run::RunConfig;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, DismissEvent, Div, EventEmitter, FocusHandle, Focusable, FontWeight,
    MouseButton, Render, ScrollHandle, Stateful, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_SM, RADIUS_XS};
use crate::base::icons::{IconName, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::motion;
use crate::base::popup;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::run::actions::{
    PopoverConfirm, PopoverDismiss, PopoverNext, PopoverPrev, PopoverQuickRun,
};
use crate::run::model::toolbar::{filter_configs, split_by_source};
use crate::run::ui::toolbar::enums::run_popover_event::RunPopoverEvent;
use crate::run::ui::toolbar::implementations::language_icon::language_icon;
use crate::run::ui::toolbar::structs::run_popover::RunPopover;

/// Width of the Run target selector popover.
pub(crate) const POPOVER_WIDTH: f32 = 344.;

impl EventEmitter<DismissEvent> for RunPopover {}
impl EventEmitter<RunPopoverEvent> for RunPopover {}

impl Focusable for RunPopover {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}

impl RunPopover {
    pub(crate) fn new(
        configs: Vec<RunConfig>,
        active_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx.new(|cx| {
            TextInput::new(tr("Filter run targets…"), cx)
                .borderless()
                .icon(IconName::Search)
        });
        let selected = active_id
            .as_deref()
            .and_then(|id| configs.iter().position(|cfg| cfg.id == id))
            .unwrap_or(0);
        let sub = cx.subscribe(&query, |this, _, _: &InputEvent, cx| {
            this.selected = 0;
            cx.notify();
        });
        Self {
            configs,
            active_id,
            query,
            selected,
            list_scroll: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            _subscriptions: vec![sub],
        }
    }

    fn visible_layout(&self, cx: &App) -> (Vec<String>, Vec<usize>) {
        let q = self.query.read(cx).text();
        let filtered = filter_configs(&self.configs, &q);
        let (proj, auto) = split_by_source(&filtered);
        let mut ids = Vec::with_capacity(proj.len() + auto.len());
        let mut child_indices = Vec::with_capacity(proj.len() + auto.len());
        let mut child_idx = 0usize;
        if !proj.is_empty() {
            child_idx += 1; // Project section header
            for cfg in proj {
                ids.push(cfg.id.clone());
                child_indices.push(child_idx);
                child_idx += 1;
            }
        }
        if !auto.is_empty() {
            child_idx += 1; // Auto-detected section header
            for cfg in auto {
                ids.push(cfg.id.clone());
                child_indices.push(child_idx);
                child_idx += 1;
            }
        }
        (ids, child_indices)
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let (ids, child_indices) = self.visible_layout(cx);
        let count = ids.len();
        if count == 0 {
            self.selected = 0;
            return;
        }
        self.selected = if forward {
            (self.selected + 1) % count
        } else {
            (self.selected + count - 1) % count
        };
        if let Some(&child_idx) = child_indices.get(self.selected) {
            self.list_scroll.scroll_to_item(child_idx);
        }
        cx.notify();
    }

    fn confirm(&mut self, quick_run: bool, cx: &mut Context<Self>) {
        let (ids, _) = self.visible_layout(cx);
        let Some(id) = ids.get(self.selected).cloned() else {
            return;
        };
        if quick_run {
            cx.emit(RunPopoverEvent::QuickRun(id));
        } else {
            cx.emit(RunPopoverEvent::Select(id));
        }
        cx.emit(DismissEvent);
    }

    fn render_list(&self, max_height: f32, ui: UiColors, cx: &Context<Self>) -> Stateful<Div> {
        let q = self.query.read(cx).text();
        let filtered = filter_configs(&self.configs, &q);
        let (proj, auto) = split_by_source(&filtered);
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut flat_index = 0usize;
        if !proj.is_empty() {
            rows.push(render_section_header(
                tr("Project"),
                Some(
                    div()
                        .font_family(theme::code_font())
                        .text_size(px(theme::TEXT_XS))
                        .text_color(ui.dim)
                        .child(flux_run::RUN_CONFIG_REL_PATH)
                        .into_any_element(),
                ),
                ui,
            ));
            for cfg in proj {
                rows.push(self.render_row(cfg, flat_index, ui, cx));
                flat_index += 1;
            }
        }
        if !auto.is_empty() {
            let count = auto.len().to_string();
            rows.push(render_section_header(
                tr("Auto-detected"),
                Some(ui::badge(count, ui.text_muted).into_any_element()),
                ui,
            ));
            for cfg in auto {
                rows.push(self.render_row(cfg, flat_index, ui, cx));
                flat_index += 1;
            }
        }
        if rows.is_empty() {
            rows.push(
                div()
                    .py_6()
                    .px_3()
                    .text_center()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr("No matching run configurations"))
                    .into_any_element(),
            );
        }
        div()
            .id("run-popover-list")
            .track_scroll(&self.list_scroll)
            .w_full()
            .max_h(px(max_height))
            .overflow_y_scroll()
            .p_1p5()
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(rows)
    }

    fn render_row(
        &self,
        cfg: &RunConfig,
        index: usize,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (glyph, color) = language_icon(cfg.language, ui);
        let is_highlighted = index == self.selected;
        let is_active = self.active_id.as_deref() == Some(cfg.id.as_str());
        let id_select = cfg.id.clone();
        let id_run = cfg.id.clone();
        let id_edit = cfg.id.clone();
        let row_bg = if is_highlighted {
            ui.list_selected
        } else {
            gpui::transparent_black()
        };
        div()
            .id(("run-pop-row", index))
            .w_full()
            .px_2()
            .py_1p5()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(RADIUS_SM))
            .bg(row_bg)
            .cursor_pointer()
            .hover(move |style| {
                style.bg(if is_highlighted {
                    ui.list_selected
                } else {
                    ui.hover
                })
            })
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.selected != index {
                    this.selected = index;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(RunPopoverEvent::Select(id_select.clone()));
                cx.emit(DismissEvent);
            }))
            .child(icon(glyph, color).size(px(14.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .font_weight(if is_active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(ui.foreground)
                                    .child(cfg.name.clone()),
                            )
                            .when(is_active, |row| {
                                row.child(icon(IconName::Check, ui.accent).size(px(12.)))
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .font_family(theme::code_font())
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(cfg.display_command()),
                    ),
            )
            .child(render_row_actions(index, id_run, id_edit, ui, cx))
            .into_any_element()
    }

    fn render_footer(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        let run_keys = ui::shortcut_for(&PopoverQuickRun, cx).unwrap_or_default();
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(ui::divider(ui))
            .child(
                div().p_1().child(
                    div()
                        .id("run-popover-configure")
                        .w_full()
                        .h(px(28.))
                        .px_2()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(RADIUS_SM))
                        .cursor_pointer()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_soft)
                        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
                        .active(motion::press)
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.emit(RunPopoverEvent::OpenModal);
                            cx.emit(DismissEvent);
                        }))
                        .child(icon(IconName::Settings, ui.text_muted).size(px(14.)))
                        .child(tr("Configure runs…")),
                ),
            )
            .child(ui::divider(ui))
            .child(div().px_3().py_1().child(ui::hint_bar(
                &[
                    ("↵", tr("Select")),
                    (&run_keys, tr("Run")),
                    ("Esc", tr("Close")),
                ],
                ui,
            )))
    }
}

fn render_section_header(
    title: &'static str,
    trailing: Option<AnyElement>,
    ui: UiColors,
) -> AnyElement {
    div()
        .w_full()
        .px_2()
        .pt_1p5()
        .pb_1()
        .flex()
        .items_center()
        .justify_between()
        .child(ui::section_label(title, ui))
        .children(trailing)
        .into_any_element()
}

fn render_row_actions(
    index: usize,
    id_run: String,
    id_edit: String,
    ui: UiColors,
    cx: &Context<RunPopover>,
) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap_1()
        .child(
            div()
                .id(("run-pop-quick", index))
                .size(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(RADIUS_XS))
                .cursor_pointer()
                .hover(move |style| style.bg(ui.pressed))
                .tooltip(ui::tooltip(tr("Run"), None))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(RunPopoverEvent::QuickRun(id_run.clone()));
                    cx.emit(DismissEvent);
                }))
                .child(icon(IconName::Play, ui.success).size(px(12.))),
        )
        .child(
            div()
                .id(("run-pop-edit", index))
                .size(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(RADIUS_XS))
                .cursor_pointer()
                .hover(move |style| style.bg(ui.pressed))
                .tooltip(ui::tooltip(tr("Edit configuration"), None))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(RunPopoverEvent::Edit(id_edit.clone()));
                    cx.emit(DismissEvent);
                }))
                .child(icon(IconName::Pencil, ui.text_muted).size(px(12.))),
        )
}

impl Render for RunPopover {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let width = (f32::from(window.viewport_size().width) - 16.).clamp(240., POPOVER_WIDTH);
        let max_height = (f32::from(window.viewport_size().height) - 150.).clamp(64., 260.);
        popup::panel(ui)
            .key_context("RunPopover")
            .track_focus(&self.focus_handle)
            .w(px(width))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_action(cx.listener(|this, _: &PopoverNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &PopoverPrev, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &PopoverConfirm, _, cx| this.confirm(false, cx)))
            .on_action(cx.listener(|this, _: &PopoverQuickRun, _, cx| this.confirm(true, cx)))
            .on_action(cx.listener(|_, _: &PopoverDismiss, _, cx| cx.emit(DismissEvent)))
            .child(
                div()
                    .w_full()
                    .px_3()
                    .py_1()
                    .border_b_1()
                    .border_color(ui.divider)
                    .child(self.query.clone()),
            )
            .child(self.render_list(max_height, ui, cx))
            .child(self.render_footer(ui, cx))
    }
}
