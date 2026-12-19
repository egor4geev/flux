//! Text with its links clickable: web addresses, plugins' patterns, the runs.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Hsla, InteractiveText, IntoElement, SharedString, StyledText,
    TextLayout, TextRun, UnderlineStyle, px,
};
use regex::Regex;

use crate::base::model::links::{
    Link, Target, activate, find, open_url, store_of, tooltip_view, url_tooltip,
};
use crate::base::theme::Theme;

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

/// The runs of a text with these byte ranges drawn as links: `color`, underlined.
pub(crate) fn link_runs(runs: Vec<TextRun>, ranges: &[Range<usize>], color: Hsla) -> Vec<TextRun> {
    if ranges.is_empty() {
        return runs;
    }
    let mut out = Vec::with_capacity(runs.len() + ranges.len() * 2);
    let mut start = 0;
    for run in runs {
        let end = start + run.len;
        // Cut the run where a link starts or ends inside it.
        let mut cuts: Vec<usize> = ranges
            .iter()
            .flat_map(|range| [range.start, range.end])
            .filter(|&cut| cut > start && cut < end)
            .collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut from = start;
        for to in cuts.into_iter().chain(std::iter::once(end)) {
            let inside = ranges
                .iter()
                .any(|range| range.start <= from && to <= range.end);
            let mut piece = run.clone();
            piece.len = to - from;
            if inside {
                piece.color = color;
                piece.underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    color: Some(color),
                    wavy: false,
                });
            }
            out.push(piece);
            from = to;
        }
        start = end;
    }
    out
}

/// Text with clickable ranges (byte ranges of `text`, by their start, not overlapping): drawn as
/// links in `color` — plain styled text without any.
pub(crate) fn clickable_text(
    id: impl Into<ElementId>,
    text: SharedString,
    runs: Vec<TextRun>,
    targets: Vec<(Range<usize>, Target)>,
    color: Hsla,
) -> AnyElement {
    clickable_text_laid(id, text, runs, targets, color).0
}

/// As [`clickable_text`], with the text's layout (where the mouse is in it, once laid out).
pub(crate) fn clickable_text_laid(
    id: impl Into<ElementId>,
    text: SharedString,
    runs: Vec<TextRun>,
    targets: Vec<(Range<usize>, Target)>,
    color: Hsla,
) -> (AnyElement, TextLayout) {
    if targets.is_empty() {
        let styled = StyledText::new(text).with_runs(runs);
        let layout = styled.layout().clone();
        return (styled.into_any_element(), layout);
    }
    let ranges: Vec<Range<usize>> = targets.iter().map(|(range, _)| range.clone()).collect();
    let runs = link_runs(runs, &ranges, color);
    let styled = StyledText::new(text).with_runs(runs);
    let layout = styled.layout().clone();
    let targets = Rc::new(targets);
    let clicked = targets.clone();
    let element = InteractiveText::new(id, styled)
        .on_click(ranges, move |index, window, cx| match clicked.get(index) {
            Some((_, Target::Plugin(link))) => {
                let store = store_of(window, cx);
                activate(link, store, cx);
            }
            Some((_, Target::Url(url))) => open_url(url, cx),
            None => {}
        })
        .tooltip(move |index, window, cx| {
            let (_, target) = targets.iter().find(|(range, _)| range.contains(&index))?;
            match target {
                Target::Plugin(link) => {
                    let store = store_of(window, cx);
                    tooltip_view(link, store, cx)
                }
                Target::Url(url) => Some(url_tooltip(url, cx)),
            }
        })
        .into_any_element();
    (element, layout)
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

/// Text in one font and color whose plugin links click and show tooltips: a commit's message.
pub(crate) fn linked_plain(
    id: impl Into<ElementId>,
    text: SharedString,
    font: gpui::Font,
    color: Hsla,
    cx: &App,
) -> AnyElement {
    let run = TextRun {
        len: text.len(),
        font,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let targets = plugin_targets(&text, &[]);
    clickable_text(id, text, vec![run], targets, Theme::ui(cx).accent_text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::theme;

    fn run(len: usize) -> TextRun {
        TextRun {
            len,
            font: gpui::font(theme::code_font()),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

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

    #[test]
    fn link_ranges_cut_the_runs() {
        let accent = gpui::red();
        // "Fix TRACK-142 now": a run of 4, then one of 13 holding the link at 4..13.
        let runs = link_runs(
            vec![run(4), run(13)],
            &[Range { start: 4, end: 13 }],
            accent,
        );
        let lens: Vec<_> = runs.iter().map(|run| run.len).collect();
        assert_eq!(lens, vec![4, 9, 4]);
        assert_eq!(runs[1].color, accent);
        assert!(runs[1].underline.is_some());
        assert!(runs[0].underline.is_none() && runs[2].underline.is_none());

        // A link across two runs is cut in both.
        let runs = link_runs(vec![run(6), run(6)], &[Range { start: 3, end: 9 }], accent);
        let lens: Vec<_> = runs.iter().map(|run| run.len).collect();
        assert_eq!(lens, vec![3, 3, 3, 3]);
        let linked: Vec<_> = runs.iter().map(|run| run.underline.is_some()).collect();
        assert_eq!(linked, vec![false, true, true, false]);
        assert_eq!(runs.iter().map(|run| run.len).sum::<usize>(), 12);
    }
}
