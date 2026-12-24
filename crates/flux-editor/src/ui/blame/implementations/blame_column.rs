//! The column of annotations: its width, painting it, the line under the mouse.

use std::time::Instant;

use gpui::{Bounds, HitboxBehavior, Pixels, Point, TextRun, Window, fill, font, point, px, size};

use crate::Editor;
use crate::element::LayoutCache;
use crate::model::blame::OLDEST_SHADE;
use crate::ui::blame::{BlamePaint, BlameState, WidthGlide};
use flux_base::motion;
use flux_base::theme::{self, UiColors};

/// "2026-10-09".
const DATE_CHARS: usize = 10;

/// Labels are a little smaller than the code.
fn label_font_size() -> f32 {
    theme::font_size() - 2.
}

// --- The column ---

/// The width of the annotation column (0 without annotations): date, author, padding. A new width
/// glides in ([`WidthGlide`]), asking for frames while it does.
pub fn column_width(state: &BlameState, em: Pixels, window: &Window) -> Pixels {
    let target = match &state.annotations {
        Some(annotations) => {
            let chars = DATE_CHARS + 2 + annotations.author_chars.max(6);
            // The labels are smaller than the code: their characters are narrower.
            f32::from(em * (chars as f32 * label_font_size() / theme::font_size()) + px(12.))
        }
        None => 0.,
    };
    let mut glide = state.width.get();
    if (glide.to - target).abs() > 0.01 {
        // From where it is on its way.
        glide = WidthGlide {
            from: glide.at().0,
            to: target,
            since: motion::enabled().then(Instant::now),
        };
        state.width.set(glide);
    }
    let (width, done) = glide.at();
    if !done {
        window.request_animation_frame();
    }
    px(width.max(0.))
}

/// Lays out the column for the visible lines `first..last` in `column`.
pub fn prepaint(
    state: &BlameState,
    layout: &LayoutCache,
    last_line: usize,
    column: Bounds<Pixels>,
    ui: &UiColors,
    window: &mut Window,
) -> BlamePaint {
    let mut paint = BlamePaint::default();
    let Some(annotations) = state.annotations.as_ref().filter(|a| a.loaded) else {
        return paint;
    };
    if column.size.width <= px(0.) {
        return paint;
    }
    // The first labels fade in.
    let shown = annotations
        .loaded_at
        .map_or(1., |since| motion::animate(since, motion::FADE, window));
    let text_system = window.text_system().clone();
    let font = font(theme::code_font());
    let font_size = px(label_font_size());
    let run = |len: usize, color| TextRun {
        len,
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let first = layout.first_line;
    let line_height = layout.line_height;
    let date_x = column.left() + px(6.);
    let author_x = date_x
        + (column.size.width - px(12.))
            * ((DATE_CHARS + 2) as f32 / (DATE_CHARS + 2 + annotations.author_chars.max(6)) as f32);
    for line in layout.shown_lines().take_while(|line| *line < last_line) {
        let Some(commit) = annotations.lines.get(line).copied().flatten() else {
            continue;
        };
        let top = layout.line_top(line);
        let shade = annotations
            .shades
            .get(commit)
            .copied()
            .unwrap_or(OLDEST_SHADE);
        let background = if annotations.hovered == Some(commit) {
            ui.hover
        } else {
            UiColors::tint(ui.blame_recent, ui.blame_recent.a * shade)
        }
        .opacity(shown);
        // All the rows of a line that wraps (part 10.5); the labels go on its first.
        paint.quads.push(fill(
            Bounds::new(
                point(column.left(), top),
                size(column.size.width, layout.line_bottom(line) - top),
            ),
            background,
        ));
        let starts_run =
            line == first || annotations.lines.get(line - 1).copied().flatten() != Some(commit);
        if !starts_run {
            continue;
        }
        let Some((date, author)) = annotations.labels.get(commit) else {
            continue;
        };
        let color = if annotations.hovered == Some(commit) {
            ui.foreground
        } else {
            ui.text_muted
        }
        .opacity(shown);
        let y = top + (line_height - font_size * 1.3) / 2.;
        for (text, x) in [(date, date_x), (author, author_x)] {
            let runs = [run(text.len(), color)];
            let shaped = text_system.shape_line(text.clone(), font_size, &runs, None);
            paint.labels.push((shaped, point(x, y)));
        }
    }
    paint.hitbox = Some(window.insert_hitbox(column, HitboxBehavior::Normal));
    paint.bounds = Some(column);
    paint
}

/// The line under a point of the column, and its commit.
pub(in crate::ui::blame) fn hit(
    editor: &Editor,
    position: Point<Pixels>,
) -> Option<(usize, Option<usize>)> {
    let column = editor.blame.column?;
    if !column.contains(&position) {
        return None;
    }
    let layout = editor.layout.as_ref()?;
    let annotations = editor.blame.annotations.as_ref()?;
    let line = layout.line_at_y(position.y)?;
    Some((line, annotations.lines.get(line).copied().flatten()))
}
