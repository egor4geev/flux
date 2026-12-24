//! The column of annotations: its width, painting it, the line under the mouse.

use std::time::Instant;

use gpui::{
    Bounds, FontStyle, HitboxBehavior, Pixels, Point, SharedString, TextRun, Window, fill, font,
    point, px, size,
};

use crate::Editor;
use crate::element::LayoutCache;
use crate::ui::blame::{BlamePaint, BlameState, WidthGlide};
use flux_base::i18n::tr;
use flux_base::motion;
use flux_base::theme::{self, UiColors};

const WIDTH: f32 = 158.;

/// The labels: their size, where they start, between the day and the surname, the least room of the day, and what is left
/// after them.
const TEXT: f32 = 11.5;
const LEFT: f32 = 12.;
const GAP: f32 = 7.;
const DAY: f32 = 44.;
const RIGHT: f32 = 8.;

/// The commit under the mouse.
const HOVERED: f32 = 0.26;

// --- The column ---

impl Editor {
    /// Where this frame has the gutter: the annotations are there, `column` wide (or nothing), and the change markers are at
    /// its left edge.
    pub(crate) fn gutter_placed(&mut self, column: Bounds<Pixels>) {
        self.git.gutter_left = column.left();
        self.blame.column = (column.size.width > px(0.)).then_some(column);
    }
}

/// The width of the annotation column (0 without annotations). A new width glides in ([`WidthGlide`]), asking for frames
/// while it does.
pub fn column_width(state: &BlameState, window: &Window) -> Pixels {
    let target = match &state.annotations {
        Some(_) => WIDTH,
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
    let label = |text: &SharedString, italic: bool, color| {
        let mut font = font(theme::ui_font());
        if italic {
            font.style = FontStyle::Italic;
        }
        let run = TextRun {
            len: text.len(),
            font,
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(text.clone(), px(TEXT), &[run], None)
    };
    let first = layout.first_line;
    let left = column.left() + px(LEFT);
    let right = column.right() - px(RIGHT);
    for line in layout.shown_lines().take_while(|line| *line < last_line) {
        let Some(commit) = annotations.lines.get(line).copied() else {
            continue;
        };
        let top = layout.line_top(line);
        let hovered = commit.is_some() && annotations.hovered == commit;
        if let Some(commit) = commit {
            let heat = annotations.heat.get(commit).copied().unwrap_or_default();
            let share = if hovered { HOVERED } else { heat };
            // All the rows of a line that wraps (part 10.5); the labels go on its first.
            paint.quads.push(fill(
                Bounds::new(
                    point(column.left(), top),
                    size(column.size.width, layout.line_bottom(line) - top),
                ),
                UiColors::tint(ui.accent, share * shown),
            ));
        }
        if line != first && annotations.lines.get(line - 1) == Some(&commit) {
            continue;
        }
        let color = if hovered {
            ui.foreground
        } else {
            ui.text_muted
        }
        .opacity(shown);
        let y = top;
        let Some(commit) = commit else {
            let text = label(&tr("Not committed").into(), true, color);
            paint.labels.push((text, point(left, y), right));
            continue;
        };
        let Some((day, author)) = annotations.labels.get(commit) else {
            continue;
        };
        let day = label(day, false, color);
        let author_x = left + day.width.max(px(DAY)) + px(GAP);
        paint.labels.push((day, point(left, y), right));
        paint
            .labels
            .push((label(author, false, color), point(author_x, y), right));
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
