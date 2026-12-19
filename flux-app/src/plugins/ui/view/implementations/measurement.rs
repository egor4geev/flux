use flux_plugin::api::ui::Span;
use gpui::{TextRun, px};

use crate::plugins::model::view::{keep_bytes, single_line};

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
