//! Web addresses and non-overlapping plugin targets in text.

use std::ops::Range;

use regex::Regex;

use crate::base::model::links::{Link, Target, find};

/// Bare web addresses in plain text (`https://…`, `http://…`): their byte ranges, without the
/// punctuation that ends a sentence after them and a closing bracket the address didn't open.
pub(crate) fn web_links(text: &str) -> Vec<Range<usize>> {
    thread_local! {
        static URL: Regex = Regex::new(r#"https?://[^\s<>"'`]+"#).expect("a valid regex");
    }
    if !text.contains("://") {
        return Vec::new();
    }
    URL.with(|url| {
        url.find_iter(text)
            .filter_map(|found| {
                let mut end = found.end();
                loop {
                    let address = &text[found.start()..end];
                    let Some(last) = address.chars().last() else {
                        break;
                    };
                    let unopened =
                        |open: char| address.matches(open).count() < address.matches(last).count();
                    let trim = match last {
                        '.' | ',' | ';' | ':' | '!' | '?' | '*' | '_' => true,
                        ')' => unopened('('),
                        ']' => unopened('['),
                        '}' => unopened('{'),
                        _ => false,
                    };
                    if !trim {
                        break;
                    }
                    end -= last.len_utf8();
                }
                // Something after the scheme: not a lone `https://`.
                (end > found.start() + "https://".len()).then(|| found.start()..end)
            })
            .collect()
    })
}

/// The plugins' links of `text` as targets, leaving out those that overlap `taken` (byte ranges
/// already clickable).
pub(crate) fn plugin_targets(text: &str, taken: &[Range<usize>]) -> Vec<(Range<usize>, Target)> {
    targets(find(None, text), taken)
}

pub(in crate::base::model::links) fn targets(
    links: Vec<Link>,
    taken: &[Range<usize>],
) -> Vec<(Range<usize>, Target)> {
    links
        .into_iter()
        .filter(|link| {
            !taken
                .iter()
                .any(|range| range.start < link.range.end && link.range.start < range.end)
        })
        .map(|link| (link.range.clone(), Target::Plugin(link)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_web_addresses_end_where_the_sentence_goes_on() {
        let text = "See https://x.y/a_(b). And (http://c.d/e), or https://, https://f.g?h=1!";
        let found: Vec<_> = web_links(text)
            .into_iter()
            .map(|range| &text[range])
            .collect();
        assert_eq!(
            found,
            vec!["https://x.y/a_(b)", "http://c.d/e", "https://f.g?h=1"]
        );
        assert!(web_links("no links here").is_empty());
    }
}
