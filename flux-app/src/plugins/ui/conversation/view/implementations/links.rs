use flux_plugin::api::ui::RichSpan;
use gpui::{FontStyle, FontWeight, StrikethroughStyle, TextRun, UnderlineStyle, font, px};

use crate::base::theme::{self, UiColors};
use crate::plugins::model::conversation::view::record_ranges;

/// The text runs of rich spans: the text, its runs, the highlights (matches), the links and the
/// spoilers (byte ranges).
#[allow(clippy::type_complexity)]
pub(in crate::plugins::ui::conversation) fn rich_runs(
    spans: &[RichSpan],
    spoilers_open: bool,
    ui: UiColors,
) -> (
    String,
    Vec<TextRun>,
    Vec<(std::ops::Range<usize>, String)>,
    Vec<std::ops::Range<usize>>,
) {
    let mut text = String::new();
    let mut runs = Vec::new();
    let mut links = Vec::new();
    let mut spoilers = Vec::new();
    for span in spans {
        if span.text.is_empty() {
            continue;
        }
        let start = text.len();
        text.push_str(&span.text);
        let range = start..text.len();
        let mut run_font = font(if span.code {
            theme::code_font()
        } else {
            theme::UI_FONT
        });
        if span.bold {
            run_font.weight = FontWeight::SEMIBOLD;
        }
        if span.italic {
            run_font.style = FontStyle::Italic;
        }
        let hidden = span.spoiler && !spoilers_open;
        let color = if hidden {
            UiColors::tint(ui.text_muted, 0.0)
        } else if span.link.is_some() {
            ui.accent_text
        } else {
            ui.foreground
        };
        runs.push(TextRun {
            len: span.text.len(),
            font: run_font,
            color,
            // A search's match is the run's own background: gpui's delayed highlights would lay the
            // runs out again and lose the bold, the links and the code.
            background_color: if hidden {
                Some(UiColors::tint(ui.text_muted, 0.55))
            } else if span.highlight {
                Some(ui.search_match)
            } else if span.code {
                Some(UiColors::tint(ui.foreground, 0.08))
            } else {
                None
            },
            underline: (span.underline || span.link.is_some()).then(|| UnderlineStyle {
                thickness: px(1.),
                color: Some(color),
                wavy: false,
            }),
            strikethrough: span.strikethrough.then(|| StrikethroughStyle {
                thickness: px(1.),
                color: Some(color),
            }),
        });
        record_ranges(span, range, &mut links, &mut spoilers);
    }
    (text, runs, links, spoilers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::theme::Theme;

    #[test]
    fn rich_spans_make_runs_links_and_spoilers() {
        let span = |text: &str| RichSpan {
            text: text.to_string(),
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            code: false,
            spoiler: false,
            highlight: false,
            link: None,
        };
        let spans = vec![
            span("see "),
            RichSpan {
                link: Some("https://example.com".into()),
                ..span("this")
            },
            RichSpan {
                spoiler: true,
                ..span(" secret")
            },
        ];
        let ui = Theme::flux_night().ui;
        let (text, runs, links, spoilers) = rich_runs(&spans, false, ui);
        assert_eq!(text, "see this secret");
        assert_eq!(runs.len(), 3);
        assert_eq!(links, vec![(4..8, "https://example.com".to_string())]);
        assert_eq!(spoilers, vec![8..15]);
    }
}
