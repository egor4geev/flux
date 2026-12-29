//! Drawing a block's text: its links, the backdrops of its code.

use std::ops::Range;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ElementId, FontWeight, Hsla, InteractiveText, SharedString, StyledText,
    Window, div,
};

use crate::model::markdown_preview::{Destination, resolve, with_pills};
use crate::ui::markdown_preview::{Ctx, Target, pill_backdrops};
use flux_base::links;
use flux_base::markdown::{self, Span};
use flux_base::theme::UiColors;

/// Text whose links click: web links open in the browser, files in Flux, anchors scroll the
/// preview, plugins' links go to their plugins.
pub(in crate::ui::markdown_preview) fn doc_text(
    id: ElementId,
    spans: &[Span],
    color: Hsla,
    weight: FontWeight,
    ctx: &Rc<Ctx>,
    ui: UiColors,
) -> AnyElement {
    let (spans, pills) = with_pills(spans);
    let (text, mut runs) = markdown::styled_parts(&spans, color, ui, weight, false, None);
    // A run's own background fills the whole line: the backdrops of code are painted apart.
    for run in &mut runs {
        run.background_color = None;
    }
    let targets = link_targets(&text, &spans, ctx);
    let ranges: Vec<Range<usize>> = targets.iter().map(|(range, _)| range.clone()).collect();
    if !ranges.is_empty() {
        runs = links::link_runs(runs, &ranges, ui.accent_text);
    }
    let text = StyledText::new(SharedString::from(text)).with_runs(runs);
    let layout = text.layout().clone();
    let element = if ranges.is_empty() {
        text.into_any_element()
    } else {
        clickable(id, text, ranges, targets, ctx)
    };
    if pills.is_empty() {
        return element;
    }
    div()
        .relative()
        .child(pill_backdrops(pills, layout, ui))
        .child(element)
        .into_any_element()
}

/// What clicks in `text`, in order: the links as written, bare addresses, plugins' links.
fn link_targets(text: &str, spans: &[Span], ctx: &Ctx) -> Vec<(Range<usize>, Target)> {
    let mut targets: Vec<(Range<usize>, Target)> = Vec::new();
    let mut code = Vec::new();
    let mut start = 0;
    for span in spans.iter().filter(|span| !span.text.is_empty()) {
        let range = start..start + span.text.len();
        start = range.end;
        if let Some(target) = &span.target {
            if let Some(destination) = resolve(target, ctx.dir.as_deref()) {
                targets.push((range, Target::Go(destination)));
            }
        } else if span.style.code || span.style.link || span.style.kbd {
            code.push(range);
        } else {
            for found in links::web_links(&span.text) {
                let url = span.text[found.clone()].to_string();
                targets.push((
                    range.start + found.start..range.start + found.end,
                    Target::Go(Destination::Web(url)),
                ));
            }
        }
    }
    let taken: Vec<Range<usize>> = targets
        .iter()
        .map(|(range, _)| range.clone())
        .chain(code)
        .collect();
    targets.extend(links::plugin_targets(text, &taken).into_iter().filter_map(
        |(range, target)| match target {
            links::Target::Plugin(link) => Some((range, Target::Plugin(link))),
            links::Target::Url(_) | links::Target::File { .. } => None,
        },
    ));
    targets.sort_by_key(|(range, _)| range.start);
    targets
}

fn clickable(
    id: ElementId,
    text: StyledText,
    ranges: Vec<Range<usize>>,
    targets: Vec<(Range<usize>, Target)>,
    ctx: &Rc<Ctx>,
) -> AnyElement {
    let targets = Rc::new(targets);
    let clicked = targets.clone();
    let ctx = ctx.clone();
    InteractiveText::new(id, text)
        .on_click(ranges, move |index, window, cx| match clicked.get(index) {
            Some((_, Target::Go(destination))) => ctx.follow(destination, window, cx),
            Some((_, Target::Plugin(link))) => {
                let store = links::store_of(window, cx);
                links::activate(link, store, cx);
            }
            None => {}
        })
        .tooltip(move |index, window: &mut Window, cx: &mut App| {
            let (_, target) = targets.iter().find(|(range, _)| range.contains(&index))?;
            match target {
                Target::Go(Destination::Web(url)) => Some(links::url_tooltip(url, cx)),
                Target::Go(Destination::File(path, _)) => {
                    Some(links::url_tooltip(&path.to_string_lossy(), cx))
                }
                Target::Go(Destination::Anchor(_)) => None,
                Target::Plugin(link) => {
                    let store = links::store_of(window, cx);
                    links::tooltip_view(link, store, cx)
                }
            }
        })
        .into_any_element()
}
