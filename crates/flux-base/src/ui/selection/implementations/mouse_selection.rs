use crate::model::selection::{Drawn, Point};
use flux_agent::EntryId;
use gpui::{Bounds, Pixels, TextLayout};
/// The point of the message `entry` nearest to `position`: in the text under it, else in the
/// nearest text (above the first — its start, below the last — its end). `None` while the
/// message isn't drawn.
pub fn point_at(drawn: &Drawn, entry: EntryId, position: gpui::Point<Pixels>) -> Option<Point> {
    let drawn = drawn.borrow();
    let texts = drawn.get(&entry)?;
    let clip_bottom = texts.clip_bottom;
    let laid: Vec<(usize, &TextLayout, Bounds<Pixels>)> = texts
        .texts
        .iter()
        .enumerate()
        .filter_map(|(index, text)| {
            let layout = text.layout.as_ref()?;
            let bounds = clipped_bounds(layout.bounds(), clip_bottom)?;
            Some((index, layout, bounds))
        })
        .collect();
    // The text whose rows hold the position, the nearest by its distance across; else the
    // nearest row of texts above or below.
    let distance_x = |bounds: &Bounds<Pixels>| {
        if position.x < bounds.left() {
            bounds.left() - position.x
        } else if position.x > bounds.right() {
            position.x - bounds.right()
        } else {
            Pixels::ZERO
        }
    };
    let distance_y = |bounds: &Bounds<Pixels>| {
        if position.y < bounds.top() {
            bounds.top() - position.y
        } else if position.y > bounds.bottom() {
            position.y - bounds.bottom()
        } else {
            Pixels::ZERO
        }
    };
    let (index, layout, bounds) = laid
        .iter()
        .min_by(|a, b| {
            (distance_y(&a.2), distance_x(&a.2))
                .partial_cmp(&(distance_y(&b.2), distance_x(&b.2)))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .copied()?;
    let len = texts.texts[index].text.len();
    let clipped_tail =
        clip_bottom.is_some_and(|limit| layout.bounds().bottom() > limit + gpui::px(0.5));
    // Beside a text in its rows: the nearest place of that row.
    let byte = if position.y >= bounds.top() && position.y <= bounds.bottom() {
        let clamped_y = match clip_bottom {
            Some(limit) => position.y.min((limit - gpui::px(1.)).max(bounds.top())),
            None => position.y,
        };
        boundary_at(
            layout,
            &texts.texts[index].text,
            gpui::Point::new(position.x, clamped_y),
        )
    } else if position.y < bounds.top() {
        0
    } else if clipped_tail {
        let last_y = (bounds.bottom() - gpui::px(1.)).max(bounds.top());
        boundary_at(
            layout,
            &texts.texts[index].text,
            gpui::Point::new(bounds.right(), last_y),
        )
    } else {
        len
    };
    Some(Point {
        text: index,
        byte: byte.min(len),
    })
}

/// The position is in the rows of one of the message's texts, or beside them: a press there starts
/// a selection, one on a picture between the texts doesn't (a plugin's conversation).
pub fn in_text_rows(drawn: &Drawn, entry: EntryId, position: gpui::Point<Pixels>) -> bool {
    drawn.borrow().get(&entry).is_some_and(|texts| {
        texts
            .texts
            .iter()
            .filter_map(|text| clipped_bounds(text.layout.as_ref()?.bounds(), texts.clip_bottom))
            .any(|bounds| position.y >= bounds.top() && position.y <= bounds.bottom())
    })
}

fn clipped_bounds(
    mut bounds: Bounds<Pixels>,
    clip_bottom: Option<Pixels>,
) -> Option<Bounds<Pixels>> {
    if let Some(limit) = clip_bottom {
        if bounds.top() >= limit - gpui::px(1.) {
            return None;
        }
        let bottom = bounds.bottom().min(limit);
        bounds.size.height = (bottom - bounds.top()).max(Pixels::ZERO);
    }
    Some(bounds)
}

/// The character boundary of `text` (drawn with `layout`) nearest to `position`: past the middle
/// of a character, after it (gpui gives the character under the position).
fn boundary_at(layout: &TextLayout, text: &str, position: gpui::Point<Pixels>) -> usize {
    let byte = match layout.index_for_position(position) {
        Ok(byte) => byte,
        Err(byte) => return byte.min(text.len()),
    };
    let byte = byte.min(text.len());
    let Some(c) = text[byte..].chars().next().filter(|&c| c != '\n') else {
        return byte;
    };
    let next = byte + c.len_utf8();
    match (
        layout.position_for_index(byte),
        layout.position_for_index(next),
    ) {
        // The next character on the same row: compare with the middle.
        (Some(left), Some(right)) if right.y == left.y && right.x > left.x => {
            if position.x > left.x + (right.x - left.x) / 2. {
                next
            } else {
                byte
            }
        }
        _ => byte,
    }
}
