use flux_plugin::api::ui::RichSpan;
use std::ops::Range;

/// `http`, `https` and `mailto`: the links Flux opens in the browser by itself.
pub(in crate::plugins) fn is_web_link(link: &str) -> bool {
    ["http://", "https://", "mailto:"].iter().any(|scheme| {
        link.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

/// The web links of a text whose text isn't their address (text links): their ranges — a link's
/// runs of different styles joined — and addresses, for the tooltip. "example.com" for
/// `https://www.example.com/` is the address; "Read more" isn't.
pub(in crate::plugins) fn shown_addresses(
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

/// Records the byte ranges of one rich span while the feed builds its text runs.
pub(in crate::plugins) fn record_ranges(
    span: &RichSpan,
    range: Range<usize>,
    links: &mut Vec<(Range<usize>, String)>,
    spoilers: &mut Vec<Range<usize>>,
) {
    if let Some(link) = &span.link {
        links.push((range.clone(), link.clone()));
    }
    if span.spoiler {
        spoilers.push(range);
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixtures;
    use super::*;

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

    #[test]
    fn a_spoiler_link_keeps_both_byte_ranges() {
        let mut span = fixtures::span("🌍");
        span.link = Some("https://example.com".into());
        span.spoiler = true;
        let mut links = Vec::new();
        let mut spoilers = Vec::new();
        record_ranges(&span, 0..span.text.len(), &mut links, &mut spoilers);
        assert_eq!(links, vec![(0..4, "https://example.com".to_owned())]);
        assert_eq!(spoilers.len(), 1);
        assert_eq!(spoilers[0], 0..4);
    }
}
