use flux_plugin::api::ui::RichSpan;
use gpui::{FontStyle, FontWeight, StrikethroughStyle, TextRun, UnderlineStyle, font, px};

use crate::base::theme::{self, UiColors};

/// `http`, `https` and `mailto`: the links Flux opens in the browser by itself.
pub(in crate::plugins::ui::conversation::view) fn is_web_link(link: &str) -> bool {
    ["http://", "https://", "mailto:"].iter().any(|scheme| {
        link.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

/// The web links of a text whose text isn't their address (text links): their ranges — a link's
/// runs of different styles joined — and addresses, for the tooltip. "example.com" for
/// `https://www.example.com/` is the address; "Read more" isn't.
pub(in crate::plugins::ui::conversation::view) fn shown_addresses(
    text: &str,
    links: &[(std::ops::Range<usize>, String)],
) -> Vec<(std::ops::Range<usize>, String)> {
    let mut joined: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    for (range, link) in links {
        match joined.last_mut() {
            Some((last, last_link)) if last.end == range.start && last_link == link => {
                last.end = range.end
            }
            _ => joined.push((range.clone(), link.clone())),
        }
    }
    joined.retain(|(range, link)| {
        is_web_link(link) && bare_address(&text[range.clone()]) != bare_address(link)
    });
    joined
}

/// An address as it is read: without the scheme, `www.` and a closing `/`, in lower case.
fn bare_address(address: &str) -> String {
    let mut address = address.trim().to_lowercase();
    for scheme in ["https://", "http://", "mailto:"] {
        if let Some(rest) = address.strip_prefix(scheme) {
            address = rest.to_string();
            break;
        }
    }
    let address = address.strip_prefix("www.").unwrap_or(&address);
    address.trim_end_matches('/').to_string()
}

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
        if let Some(link) = &span.link {
            links.push((range.clone(), link.clone()));
        }
        if span.spoiler {
            spoilers.push(range);
        }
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

    #[test]
    fn text_links_show_their_address_and_addresses_do_not() {
        let text = "Read more, example.com, Bold link, @anna";
        let links = vec![
            (0..9, "https://evil.example/".to_string()),
            (11..22, "https://www.example.com/".to_string()),
            (24..28, "https://site.org".to_string()),
            (28..33, "https://site.org".to_string()),
            (35..40, "fluxgram:mention/anna".to_string()),
        ];
        assert_eq!(
            shown_addresses(text, &links),
            vec![
                (0..9, "https://evil.example/".to_string()),
                (24..33, "https://site.org".to_string()),
            ]
        );
        assert!(is_web_link("HTTPS://example.com"));
        assert!(is_web_link("mailto:anna@example.com"));
        assert!(!is_web_link("tg://resolve?domain=anna"));
        assert!(!is_web_link("fluxgram:user/101"));
    }
}
