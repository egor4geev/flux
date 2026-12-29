//! Text with its links clickable: web addresses, plugins' patterns, the runs.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Hsla, InteractiveText, IntoElement, SharedString, StyledText,
    TextLayout, TextRun, UnderlineStyle, px,
};

use crate::model::links::{Target, activate, plugin_targets};
use crate::theme::Theme;
use crate::ui::links::{open_file_link, open_url, store_of, tooltip_view, url_tooltip};

/// The runs of a text with these byte ranges drawn as links: `color`, underlined.
pub fn link_runs(runs: Vec<TextRun>, ranges: &[Range<usize>], color: Hsla) -> Vec<TextRun> {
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
pub fn clickable_text(
    id: impl Into<ElementId>,
    text: SharedString,
    runs: Vec<TextRun>,
    targets: Vec<(Range<usize>, Target)>,
    color: Hsla,
) -> AnyElement {
    clickable_text_laid(id, text, runs, targets, color).0
}

/// As [`clickable_text`], with the text's layout (where the mouse is in it, once laid out).
pub fn clickable_text_laid(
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
        .on_click(ranges, move |index, window, cx| {
            if let Some((_, target)) = clicked.get(index) {
                activate_target(target, window, cx);
            }
        })
        .tooltip(move |index, window, cx| {
            let (_, target) = targets.iter().find(|(range, _)| range.contains(&index))?;
            target_tooltip(target, window, cx)
        })
        .into_any_element();
    (element, layout)
}

/// Follows a clicked link target (plugin link, web URL, or local `file://` path).
pub fn activate_target(target: &Target, window: &mut gpui::Window, cx: &mut App) {
    match target {
        Target::Plugin(link) => {
            let store = store_of(window, cx);
            activate(link, store, cx);
        }
        Target::Url(url) => open_url(url, cx),
        Target::File { path, line } => open_file_link(path.clone(), *line, window, cx),
    }
}

/// Builds a hover tooltip view for a link target.
pub fn target_tooltip(
    target: &Target,
    window: &mut gpui::Window,
    cx: &mut App,
) -> Option<gpui::AnyView> {
    match target {
        Target::Plugin(link) => {
            let store = store_of(window, cx);
            tooltip_view(link, store, cx)
        }
        Target::Url(url) => Some(url_tooltip(url, cx)),
        Target::File { path, line } => {
            let display = match line {
                Some(line) => format!("{}:{}", path.display(), line + 1),
                None => path.display().to_string(),
            };
            Some(url_tooltip(&display, cx))
        }
    }
}

/// Text in one font and color whose plugin links click and show tooltips: a commit's message.
pub fn linked_plain(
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
    use crate::theme;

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
