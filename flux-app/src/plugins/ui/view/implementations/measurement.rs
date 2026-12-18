use flux_plugin::api::ui::Span;
use gpui::{TextRun, px};

use crate::plugins::ui::view::{
    PROPERTY_LABEL_MIN_WIDTH, PROPERTY_LABEL_SHARE, TAG_GAP, single_line,
};

/// The labels' column of a properties list: as wide as its longest label, within
/// [`PROPERTY_LABEL_SHARE`] of the `available` width (a longer label truncates) and never under
/// [`PROPERTY_LABEL_MIN_WIDTH`].
pub(in crate::plugins::ui::view) fn label_column_width(widths: &[f32], available: f32) -> f32 {
    let longest = widths.iter().copied().fold(0., f32::max).ceil();
    let cap = (available * PROPERTY_LABEL_SHARE).max(PROPERTY_LABEL_MIN_WIDTH);
    longest.clamp(PROPERTY_LABEL_MIN_WIDTH, cap)
}

/// `text` cut to `width` with "…" (as gpui's own ellipsis would, when it can).
pub(in crate::plugins::ui::view) fn cut_to(
    wrapper: &mut gpui::LineWrapperHandle,
    font: &gpui::Font,
    text: &str,
    width: f32,
) -> String {
    let mut runs = vec![TextRun {
        len: text.len(),
        font: font.clone(),
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }];
    wrapper
        .truncate_line(text.to_string().into(), px(width.max(0.)), "…", &mut runs)
        .to_string()
}

/// A value's spans cut to `width` with "…" — the spans before the cut keep their styles, the one
/// it falls in ends with the ellipsis.
pub(in crate::plugins::ui::view) fn cut_spans(
    wrapper: &mut gpui::LineWrapperHandle,
    font: &gpui::Font,
    spans: &[Span],
    width: f32,
) -> Vec<Span> {
    let text: String = spans.iter().map(|span| single_line(&span.text)).collect();
    let cut = cut_to(wrapper, font, &text, width);
    if cut == text {
        return spans.to_vec();
    }
    keep_bytes(spans, cut.len() - "…".len())
}

/// The first `keep` bytes of the spans' (single-line) text, "…" after them.
fn keep_bytes(spans: &[Span], keep: usize) -> Vec<Span> {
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
pub(in crate::plugins::ui::view) fn fit_widths(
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
}
