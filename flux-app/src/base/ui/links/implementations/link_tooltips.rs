//! Tooltip views for plugin and web links.

use gpui::prelude::*;
use gpui::{AnyView, App, EntityId};

use crate::base::markdown::{self, Block};
use crate::base::model::links::{Link, request_tooltip};
use crate::base::ui::links::LinkTooltip;

pub(in crate::base::ui::links) const TOOLTIP_WIDTH: f32 = 420.;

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
