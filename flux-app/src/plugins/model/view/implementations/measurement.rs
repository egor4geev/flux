use flux_plugin::api::ui::Span;

use crate::plugins::model::view::single_line;

/// The labels' column takes at most this share of the list's width; a longer label truncates.
const PROPERTY_LABEL_SHARE: f32 = 0.4;

/// The labels' column is at least this wide (a list of short labels still lines its values up
/// with the other lists of the window).
pub(in crate::plugins) const PROPERTY_LABEL_MIN_WIDTH: f32 = 72.;

pub(in crate::plugins) const TAG_GAP: f32 = 4.;

/// The labels' column of a properties list: as wide as its longest label, within
/// [`PROPERTY_LABEL_SHARE`] of the `available` width (a longer label truncates) and never under
/// [`PROPERTY_LABEL_MIN_WIDTH`].
pub(in crate::plugins) fn label_column_width(widths: &[f32], available: f32) -> f32 {
    let longest = widths.iter().copied().fold(0., f32::max).ceil();
    let cap = (available * PROPERTY_LABEL_SHARE).max(PROPERTY_LABEL_MIN_WIDTH);
    longest.clamp(PROPERTY_LABEL_MIN_WIDTH, cap)
}

/// The first `keep` bytes of the spans' (single-line) text, "…" after them.
pub(in crate::plugins) fn keep_bytes(spans: &[Span], keep: usize) -> Vec<Span> {
    let mut left = keep;
    let mut kept = Vec::new();
    for span in spans {
        let text = single_line(&span.text);
        if left >= text.len() {
            left -= text.len();
            kept.push(Span {
                text,
                ..span.clone()
            });
            continue;
        }
        let mut end = left;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        kept.push(Span {
            text: format!("{}…", &text[..end]),
            ..span.clone()
        });
        return kept;
    }
    if let Some(last) = kept.last_mut() {
        last.text.push('…');
    }
    kept
}

/// How many of the `widths` (with [`TAG_GAP`] between) fit in `room`, keeping room for the
/// "+N" of the rest (its width by `more`).
pub(in crate::plugins) fn fit_widths(
    widths: &[f32],
    room: f32,
    mut more: impl FnMut(usize) -> f32,
) -> usize {
    let mut used = 0.;
    let mut shown = 0;
    for (index, width) in widths.iter().enumerate() {
        let next = used + if index == 0 { 0. } else { TAG_GAP } + width;
        if next > room {
            break;
        }
        used = next;
        shown += 1;
    }
    while shown > 0 && shown < widths.len() && used + TAG_GAP + more(widths.len() - shown) > room {
        shown -= 1;
        used = widths[..shown].iter().sum::<f32>() + TAG_GAP * shown.saturating_sub(1) as f32;
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_plugin::api::ui::{Span, Tone};

    #[test]
    fn a_properties_labels_column_fits_the_longest_label_within_its_share() {
        // As wide as the longest label…
        assert_eq!(label_column_width(&[60.4, 95.2, 80.], 400.), 96.);
        // …never narrower than the least width, so short labels still line their values up…
        assert_eq!(
            label_column_width(&[20., 31.], 400.),
            PROPERTY_LABEL_MIN_WIDTH
        );
        // …and not wider than its share of the list: a longer label truncates.
        assert_eq!(
            label_column_width(&[300.], 400.),
            400. * PROPERTY_LABEL_SHARE
        );
        // A list too narrow for its share keeps the least width.
        assert_eq!(label_column_width(&[300.], 100.), PROPERTY_LABEL_MIN_WIDTH);
        assert_eq!(label_column_width(&[], 400.), PROPERTY_LABEL_MIN_WIDTH);
    }

    #[test]
    fn a_value_cut_keeps_the_styles_before_the_cut() {
        let spans = vec![
            Span {
                text: "до ".into(),
                tone: Tone::Muted,
                bold: false,
                code: false,
                highlight: false,
            },
            Span {
                text: "20 октября".into(),
                tone: Tone::Error,
                bold: true,
                code: false,
                highlight: false,
            },
        ];
        // The cut falls into the second span: the first stays, the second ends with "…".
        let cut = keep_bytes(&spans, "до 20 ок".len());
        assert_eq!(cut.len(), 2);
        assert_eq!(cut[0].text, "до ");
        assert_eq!(cut[1].text, "20 ок…");
        assert_eq!(cut[1].tone, Tone::Error);
        // A cut inside a Cyrillic letter goes back to its start.
        let cut = keep_bytes(&spans, "до 20 о".len() + 1);
        assert_eq!(cut[1].text, "20 о…");
        // A cut at a span's end leaves the next span out.
        let cut = keep_bytes(&spans, "до ".len());
        assert_eq!(cut.len(), 2);
        assert_eq!(cut[1].text, "…");
    }
    #[test]
    fn tags_that_dont_fit_leave_room_for_their_count() {
        let more = |_| 24.;
        // All fit: no "+N".
        assert_eq!(fit_widths(&[40., 40.], 100., more), 2);
        // The third doesn't fit, and "+1" needs room: two of them stay.
        assert_eq!(fit_widths(&[40., 40., 40.], 120., more), 2);
        // "+2" doesn't fit after the second: one of them stays.
        assert_eq!(fit_widths(&[40., 40., 40.], 100., more), 1);
        // Not even one fits: only "+N".
        assert_eq!(fit_widths(&[300.], 100., more), 0);
    }
}
