//! The list of presets: groups, badges, a second line, the tick at the chosen one.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Corner, FontWeight, MouseDownEvent, Stateful, Window, anchored, deferred,
    div, point, px,
};

use crate::base::components::{self as ui, RADIUS_POPUP, RADIUS_SM};
use crate::base::icons::{IconName, icon};
use crate::base::motion;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::tr;
use crate::project::model::new_project::{Preset, presets};
use crate::project::ui::new_project::implementations::parts::badge;
use crate::project::ui::new_project::{NewProjectForm, Phase, Stop};

const MIN_WIDTH: f32 = 318.;
const MAX_HEIGHT: f32 = 403.;
const MIN_HEIGHT: f32 = 120.;
/// Between the list and its field, and between the list and the window's edge.
const GAP: f32 = 6.;
const MARGIN: f32 = 10.;
/// Less than this below the field, and the list looks for a better place above it.
const ENOUGH: f32 = 350.;

impl NewProjectForm {
    pub(in crate::project::ui::new_project) fn open_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.phase != Phase::Editing {
            return;
        }
        // The keys come to the form itself while the list is open.
        self.go_to(Stop::Preset, window, cx);
        self.highlight(self.preset, cx);
    }

    /// The list goes; the keyboard stays on its field.
    pub(in crate::project::ui::new_project) fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
    }

    fn highlight(&mut self, index: usize, cx: &mut Context<Self>) {
        // Upwards the first of a group comes into sight with its heading; downwards the heading is
        // there before it.
        let upwards = self.menu.is_some_and(|at| index < at);
        let heading = usize::from(upwards && starts_group(index));
        self.menu_scroll.scroll_to_item(row_of(index) - heading);
        self.menu = Some(index);
        cx.notify();
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        self.choose_preset(index, cx);
        self.close_menu(cx);
    }

    pub(in crate::project::ui::new_project) fn on_menu_key(
        &mut self,
        key: &str,
        plain: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.menu else { return };
        let count = presets().len();
        match key {
            "down" if plain => self.highlight((at + 1) % count, cx),
            "up" if plain => self.highlight((at + count - 1) % count, cx),
            "home" if plain => self.highlight(0, cx),
            "end" if plain => self.highlight(count - 1, cx),
            "enter" | "space" if plain => self.choose(at, cx),
            "escape" | "tab" => {
                self.close_menu(cx);
                self.go_to(Stop::Preset, window, cx);
            }
            _ => {}
        }
    }

    /// The open list over everything: under its field, or above it when there is more room.
    pub(in crate::project::ui::new_project) fn render_menu(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let highlighted = self.menu?;
        let ui = Theme::ui(cx);
        let field = self.preset_bounds.get();
        let view = window.viewport_size();
        let below = f32::from(view.height - field.bottom()) - GAP - MARGIN;
        let above = f32::from(field.top()) - GAP - MARGIN;
        let down = below >= above.min(ENOUGH);
        let room = if down { below } else { above };
        let (corner, y) = match down {
            true => (Corner::TopLeft, field.bottom() + px(GAP)),
            false => (Corner::BottomLeft, field.top() - px(GAP)),
        };
        let width = f32::from(field.size.width)
            .max(MIN_WIDTH)
            .min(f32::from(view.width) - 2. * MARGIN);
        let mut rows = Vec::new();
        for (index, preset) in presets().iter().enumerate() {
            if starts_group(index) {
                rows.push(
                    ui::section_label(preset.group.label(), ui)
                        .px(px(9.))
                        .pt(px(9.))
                        .pb(px(5.))
                        .into_any_element(),
                );
            }
            rows.push(
                self.render_row(index, preset, highlighted == index, ui, cx)
                    .into_any_element(),
            );
        }
        let bounds = self.preset_bounds.clone();
        let list = div()
            .id("new-project-presets")
            .occlude()
            .w(px(width))
            .max_h(px(room.clamp(MIN_HEIGHT, MAX_HEIGHT)))
            .overflow_y_scroll()
            .track_scroll(&self.menu_scroll)
            .p(px(6.))
            .rounded(px(RADIUS_POPUP))
            .bg(ui.elevated)
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .on_mouse_down_out(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                // A press on the field itself: its click closes the list.
                if !bounds.get().contains(&event.position) {
                    this.close_menu(cx);
                }
            }))
            .children(rows);
        Some(
            deferred(
                anchored()
                    .anchor(corner)
                    .position(point(field.left(), y))
                    .snap_to_window_with_margin(px(MARGIN))
                    .child(motion::Appear::fade().apply("new-project-presets-in", list)),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }

    fn render_row(
        &self,
        index: usize,
        preset: &'static Preset,
        highlighted: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        div()
            .id(("new-project-preset", index))
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .p_2()
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .when(highlighted, |row| row.bg(ui.accent_soft))
            // Only a mouse that moves: the list scrolling under a still one keeps the keyboard's row.
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.menu.is_some_and(|at| at != index) {
                    this.menu = Some(index);
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.choose(index, cx)))
            .child(badge(preset, ui))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(tr(&preset.title)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(tr(&preset.brief)),
                    ),
            )
            .when(index == self.preset, |row| {
                row.child(
                    icon(IconName::Check, ui.accent_text)
                        .flex_none()
                        .size(px(15.)),
                )
            })
    }
}

/// The preset is the first one of its group: the group's heading stands before it.
fn starts_group(index: usize) -> bool {
    let presets = presets();
    index == 0 || presets[index].group != presets[index - 1].group
}

/// The preset's place among the list's children, the headings counted.
fn row_of(index: usize) -> usize {
    index + (0..=index).filter(|index| starts_group(*index)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_counted_with_the_headings() {
        // Basic: 0 heading, 1 blank; Web: 2 heading, 3 react, 4 vue, 5 static; Services: 6…
        assert_eq!(row_of(0), 1);
        assert_eq!(row_of(1), 3);
        assert_eq!(row_of(2), 4);
        assert_eq!(row_of(4), 7);
        // Each group stands together: one heading for each.
        let headings = (0..presets().len()).filter(|index| starts_group(*index));
        assert_eq!(headings.count(), 5);
    }
}
