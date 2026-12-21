use gpui::prelude::*;
use gpui::{AnyElement, div, px};

use crate::workspace::islands::Side;

/// An island of tool windows in its slot at the window's `side`, at `frame.open` of its `full`
/// size (its tool's and its borders): the slot takes that share of the room — and of the `gap`
/// before the editor, so a closed island leaves none — the island fills the slot and clips its
/// tool, which keeps its own size, slides with the moving edge and fades in over the first half
/// of the glide. Open, the island lays out as it always did: the resize handles in the gaps show,
/// a drag resizes it at once. A tool switched away from fades out over the new one, inert.
pub(in crate::workspace) fn island_slot(
    side: Side,
    open: f32,
    full: f32,
    gap: f32,
    island: gpui::Div,
    tool: AnyElement,
    replaced: Option<(AnyElement, f32)>,
) -> AnyElement {
    let gliding = open < 1.;
    let crossfade = replaced.as_ref().map_or(1., |(_, progress)| *progress);
    // The tool on the left slides in with the island's right edge: it is laid out from that edge.
    let slide = if gliding && side == Side::Left {
        -(1. - open) * full
    } else {
        0.
    };
    let across = |element: gpui::Div| match side {
        Side::Left | Side::Right => element.flex_none().h_full(),
        Side::Bottom => element.flex_none(),
    };
    let tool = across(div())
        .ml(px(slide))
        .when(crossfade < 1., |tool| tool.opacity(crossfade))
        .child(tool);
    let replaced = replaced.map(|(element, progress)| {
        crate::base::motion::inert(
            div()
                .absolute()
                .top_0()
                .left_0()
                .when(side != Side::Bottom, |old| old.bottom_0())
                .when(side == Side::Bottom, |old| old.right_0())
                .opacity(1. - progress)
                .child(element),
        )
    });
    let island = island
        .when(gliding, |island| match side {
            Side::Left | Side::Right => island.w_full().overflow_hidden(),
            Side::Bottom => island.h_full().overflow_hidden(),
        })
        .child(tool)
        .children(replaced);
    let hidden = -(1. - open) * gap;
    across(div())
        .when(gliding, |slot| {
            let slot = slot.overflow_hidden().opacity((open / 0.5).clamp(0., 1.));
            match side {
                Side::Left => slot.w(px(full * open)).mr(px(hidden)),
                Side::Right => slot.w(px(full * open)).ml(px(hidden)),
                Side::Bottom => slot.h(px(full * open)).mt(px(hidden)),
            }
        })
        .child(island)
        .into_any_element()
}
