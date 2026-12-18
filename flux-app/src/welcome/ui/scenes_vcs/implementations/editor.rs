use gpui::prelude::*;
use gpui::{App, Div, Hsla, div, px};

use crate::base::icons;
use crate::base::theme::{Theme, UiColors};
use crate::welcome::ui::scenes::{self, CodeLine, SCENE_LINE_HEIGHT};

/// The tab bar of the small window's editor.
pub(in crate::welcome::ui::scenes_vcs) const TABS_HEIGHT: f32 = 28.;

/// The first line number of the code shown.
const FIRST_LINE: usize = 14;

/// The small window's editor: the tab bar (`color.rs` and `lib.rs`, named in the color of a changed
/// file while `changed`) and the code with its change marks in the gutter (`marks`: line index and
/// color, at `marks_alpha`); `current` — the caret's line.
pub(in crate::welcome::ui::scenes_vcs) fn editor_island(
    lines: &[CodeLine],
    marks: &[(usize, Hsla)],
    marks_alpha: f32,
    current: Option<usize>,
    changed: bool,
    cx: &App,
) -> Div {
    let ui = Theme::ui(cx);
    let name_color = if changed {
        ui.vcs_modified
    } else {
        ui.foreground
    };
    let tab = |name: &'static str, active: bool| {
        div()
            .h(px(20.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(5.))
            .when(active, |tab| {
                tab.bg(ui.pressed).border_1().border_color(ui.island_border)
            })
            .child(icons::file_icon(name, &ui).render().size(px(11.)))
            .child(
                div()
                    .text_color(if active {
                        name_color
                    } else {
                        UiColors::tint(name_color, 0.7)
                    })
                    .child(name),
            )
    };
    let tabs = div()
        .h(px(TABS_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .px(px(6.))
        .border_b_1()
        .border_color(ui.divider)
        .child(tab("color.rs", true))
        .child(tab("lib.rs", false));
    let gutter = marks.iter().map(|(line, color)| {
        div()
            .absolute()
            .left(px(36.))
            .top(px(6. + *line as f32 * SCENE_LINE_HEIGHT + 2.))
            .w(px(3.))
            .h(px(SCENE_LINE_HEIGHT - 4.))
            .rounded(px(1.5))
            .bg(UiColors::tint(*color, color.a * marks_alpha))
    });
    scenes::island(cx).flex().flex_col().child(tabs).child(
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(scenes::code_lines(lines, FIRST_LINE, current, cx))
            .children(gutter),
    )
}
