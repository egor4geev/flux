//! Pictures: their box in the column.

use crate::editor::model::markdown_preview::{Dimension, Image};

/// The size a picture is shown at in a column `column` px wide: its `width` (pixels or a share),
/// otherwise its own, never wider than the column; the height by its proportions (`None` while
/// they are unknown).
pub(in crate::editor) fn picture_box(image: &Image, column: f32) -> (f32, Option<f32>) {
    let own = image.size;
    let wanted = match image.width {
        Some(Dimension::Percent(percent)) => column * percent / 100.,
        Some(Dimension::Pixels(pixels)) => pixels,
        None => own.map_or(column, |(width, _)| width),
    };
    let width = wanted.min(column).max(1.);
    let height = match own {
        Some((own_width, own_height)) if own_width > 0. => Some(width * own_height / own_width),
        _ => image.height,
    };
    (width, height)
}
