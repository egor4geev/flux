//! The bulb in the gutter: the caret's line has a problem, and a click offers what to do.

use flux_core::text::{line_len, line_start};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, MouseButton, Window, div, px};

use crate::Editor;
use crate::diagnostics::{Diagnostic, Severity};
use crate::model::code_actions::overlapping;
use crate::ui::breakpoints::{slot_width, stripe_room};
use crate::ui::code_actions::ShowContextActions;
use crate::ui::element::gutter;
use crate::ui::gutter_marks::COLUMN;
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::Theme;

/// The button, where the line's number leaves room for it.
const SIZE: f32 = 20.;

const LEFT: f32 = 4.;

/// The errors and warnings of the caret's line; the worst one's color is the bulb's.
pub(in crate::ui::code_actions) fn line_problems(
    editor: &Editor,
) -> impl Iterator<Item = &Diagnostic> {
    let text = editor.document.text();
    let head = editor.document.selection().primary().head;
    let line = text.char_to_line(head);
    let start = line_start(text, line);
    let end = start + line_len(text, line);
    editor.diagnostics.iter().filter(move |problem| {
        let range = &problem.range;
        problem.severity <= Severity::Warning && range.start <= end && range.end >= start
    })
}

/// The bulb by the number of the caret's line, over the text area's gutter: it takes no room of
/// its own — a long number makes it smaller — and leaves the changes' stripe at the gutter's
/// other edge alone.
pub fn bulb(editor: &Editor, window: &Window, cx: &mut Context<Editor>) -> Option<AnyElement> {
    if editor.preview || editor.is_read_only() || editor.behind {
        return None;
    }
    let severity = line_problems(editor)
        .map(|problem| problem.severity)
        .min()?;
    let layout = editor.layout.as_ref()?;
    let ui = Theme::ui(cx);
    let color = severity.color(&ui)?;
    let text = editor.document.text();
    let line = text.char_to_line(editor.document.selection().primary().head);
    let row = editor.wrap.row_of(text, line_start(text, line));
    let line_height = f32::from(layout.line_height);
    let top = row as f32 * line_height - editor.scroll.y;
    let height = f32::from(layout.text_bounds.size.height);
    if top <= -line_height || top >= height {
        return None;
    }
    // Past the annotations, up to the number.
    let annotations = editor
        .blame
        .column
        .map_or(0., |column| f32::from(column.size.width));
    let room = f32::from(gutter::number_left(editor, line + 1, gutter::em(window)));
    let mut left = LEFT.min((room - SIZE).max(1.));
    let mut size = SIZE.min(room - left);
    let mut back = ui.editor;
    if let Some(slot) = slot_width(editor) {
        // Where a breakpoint would be. The line has one, or the program stands there: where it would
        // be run, if nothing is; ⌥⏎ shows the actions either way.
        let taken = editor.breakpoint_at(line).is_some()
            || editor.execution().is_some_and(|mark| mark.line == line);
        size = SIZE.min(line_height);
        left = f32::from(slot) - f32::from(slot - stripe_room(editor)?) / 2. - size / 2.;
        if taken {
            if !editor.has_free_mark_place(line) {
                return None;
            }
            let text_left = f32::from(gutter::width(editor, gutter::em(window)));
            left = text_left - (COLUMN + size) / 2.;
            back = gpui::transparent_black();
        }
    }
    let keys = ui::shortcut_for(&ShowContextActions, cx);
    Some(
        div()
            .id("context-actions-bulb")
            .absolute()
            .left(px(annotations + left))
            .top(px(top + (line_height - size) / 2.))
            .size(px(size))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_SM))
            .bg(back)
            .cursor_pointer()
            .hover(move |style| style.bg(ui.editor.blend(ui.hover)))
            .tooltip(ui::tooltip(tr("Show Context Actions"), keys))
            // The press is the bulb's, not the text's: the selection stays.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|editor, _: &ClickEvent, window, cx| {
                to_problem(editor, cx);
                window.focus(&editor.focus_handle);
                window.dispatch_action(Box::new(ShowContextActions), cx);
            }))
            .child(icon(IconName::Bulb, color).size(px((size - 4.).clamp(10., 14.))))
            .into_any_element(),
    )
}

/// The actions are asked for at the caret: away from the line's problems, it goes to the first.
fn to_problem(editor: &mut Editor, cx: &mut Context<Editor>) {
    let selection = editor.document.selection().primary();
    let range = selection.from()..selection.to();
    if overlapping(line_problems(editor), range).next().is_some() {
        return;
    }
    let first = line_problems(editor)
        .map(|problem| problem.range.start)
        .min();
    if let Some(start) = first {
        editor.select_range(start..start, cx);
    }
}
