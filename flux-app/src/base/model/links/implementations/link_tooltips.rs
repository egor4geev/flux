//! The tooltip over a link: asked of its plugin, or the address itself.

use std::time::Duration;

use flux_plugin::api::events::Event;
use gpui::prelude::*;
use gpui::{AnyView, App, EntityId};

use crate::base::markdown::{self, Block};
use crate::base::model::links::{Link, LinkTooltip, REGISTRY, target};

/// How long a hovered link waits for its plugin's tooltip.
pub(in crate::base::model::links) const TOOLTIP_TIMEOUT: Duration = Duration::from_secs(3);

pub(in crate::base::model::links) const TOOLTIP_WIDTH: f32 = 420.;

/// Asks the link's plugin for a tooltip: `answer` gets its Markdown (none — nothing to show, or
/// no answer in [`TOOLTIP_TIMEOUT`]). False when the pattern has no tooltips or its plugin is gone.
pub(crate) fn request_tooltip(
    link: &Link,
    store: Option<EntityId>,
    cx: &mut App,
    answer: impl FnOnce(Option<String>, &mut App) + 'static,
) -> bool {
    if !link.tooltip {
        return false;
    }
    let Some(target) = target(link, store) else {
        return false;
    };
    let request = REGISTRY.with_borrow_mut(|registry| {
        registry.next_request += 1;
        let request = registry.next_request;
        registry
            .waiting
            .insert(request, (link.plugin.clone(), Box::new(answer)));
        request
    });
    target.read(cx).send_to(
        &link.plugin,
        Event::LinkHovered((request, link.pattern.clone(), link.text.clone())),
    );
    cx.spawn(async move |cx| {
        cx.background_executor().timer(TOOLTIP_TIMEOUT).await;
        cx.update(|cx| {
            let answer = REGISTRY
                .with_borrow_mut(|registry| registry.waiting.remove(&request))
                .map(|(_, answer)| answer);
            if let Some(answer) = answer {
                answer(None, cx);
            }
        })
        .ok();
    })
    .detach();
    true
}

/// A link's tooltip view for gpui's tooltips (`InteractiveText::tooltip`): asks the plugin now.
pub(crate) fn tooltip_view(link: &Link, store: Option<EntityId>, cx: &mut App) -> Option<AnyView> {
    if !link.tooltip {
        return None;
    }
    let view = cx.new(|_| LinkTooltip { blocks: None });
    let weak = view.downgrade();
    let asked = request_tooltip(link, store, cx, move |markdown, cx| {
        weak.update(cx, |tooltip, cx| {
            tooltip.blocks = markdown.map(|markdown| markdown::parse(&markdown));
            cx.notify();
        })
        .ok();
    });
    asked.then(|| view.into())
}

/// A web link's tooltip: its address, as browsers show it.
pub(crate) fn url_tooltip(url: &str, cx: &mut App) -> AnyView {
    let blocks = vec![Block::Paragraph(vec![markdown::Span::plain(url)])];
    cx.new(|_| LinkTooltip {
        blocks: Some(blocks),
    })
    .into()
}
