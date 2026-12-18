use std::time::Instant;

use gpui::{AnyElement, AnyView, App, StyleRefinement, Window, div, prelude::*, px};

use super::Workspace;
use crate::plugins::ToolKey;

/// A tool window of the island on the right: Notifications or a plugin's window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RightTool {
    Plugin(ToolKey),
}

/// What the left island shows: the Claude console, a plugin's window (API 0.5), the commit window
/// or the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LeftTool {
    Console,
    Plugin(ToolKey),
    Commit,
    Tree,
}

/// What the island under the editor shows: the Git window or the terminals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BottomTool {
    Git,
    Terminal,
}

/// The side of the window an island of tool windows sits at; it glides open from the other edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Bottom,
    Right,
}

/// An island of tool windows opening, closing and changing its tool (`crate::motion`): the share
/// of its size it takes glides with `SMOOTH` from wherever it was; the tool it showed stays —
/// drawn without input — while it glides closed; after a switch, the tool shown before fades out
/// over the new one, the size as it was. The focus never waits: it moves when the tool does.
pub(super) struct IslandGlide<K> {
    /// What the island showed in the last frame (`None`: closed); unset before the first frame,
    /// which shows the island as it is.
    shown: Option<Option<K>>,
    /// The glide of its share of the size: from, to, since when.
    from: f32,
    to: f32,
    since: Instant,
    /// The tool drawn while the island glides closed.
    leaving: Option<K>,
    /// The tool shown before a switch, and when it happened.
    replaced: Option<(K, Instant)>,
}

/// An island's look in this frame ([`IslandGlide::frame`]).
pub(super) struct IslandFrame<K> {
    pub(super) tool: K,
    /// The island has closed: drawn without input until its glide ends.
    pub(super) leaving: bool,
    /// The share of its size it takes, 0 → 1; below 1 it clips its tool.
    pub(super) open: f32,
    /// The tool shown before a switch, and how far its crossfade has come (0 → 1).
    pub(super) replaced: Option<(K, f32)>,
}

impl<K: Copy + PartialEq> IslandGlide<K> {
    pub(super) fn new() -> Self {
        Self {
            shown: None,
            from: 0.,
            to: 0.,
            since: Instant::now(),
            leaving: None,
            replaced: None,
        }
    }

    /// The share of its size the island takes now, and whether the glide has ended.
    fn value(&self) -> (f32, bool) {
        if self.from == self.to {
            return (self.to, true);
        }
        let (t, done) = crate::motion::SMOOTH.at(self.since.elapsed());
        if done {
            (self.to, true)
        } else {
            (crate::motion::lerp(self.from, self.to, t), false)
        }
    }

    /// Follows what the island shows in this frame (`now`) and returns how to draw it — `None`
    /// when it is closed and its glide has ended — asking for frames while it moves.
    pub(super) fn frame(&mut self, now: Option<K>, window: &Window) -> Option<IslandFrame<K>> {
        match self.shown.replace(now) {
            None => {
                let open = if now.is_some() { 1. } else { 0. };
                (self.from, self.to) = (open, open);
            }
            Some(before) if before != now => {
                let (current, _) = self.value();
                let animate = crate::motion::enabled();
                match (before, now) {
                    (Some(tool), None) => {
                        (self.from, self.to, self.since) = (current, 0., Instant::now());
                        self.leaving = animate.then_some(tool);
                        self.replaced = None;
                    }
                    (None, Some(_)) => {
                        (self.from, self.to, self.since) = (current, 1., Instant::now());
                        self.leaving = None;
                    }
                    (Some(tool), Some(_)) => {
                        self.replaced = animate.then(|| (tool, Instant::now()));
                    }
                    (None, None) => {}
                }
            }
            Some(_) => {}
        }
        let (open, done) = self.value();
        if !done {
            window.request_animation_frame();
        } else if self.to == 0. {
            self.leaving = None;
        }
        if self
            .replaced
            .is_some_and(|(_, since)| !crate::motion::running(since, crate::motion::FADE))
        {
            self.replaced = None;
        }
        let (tool, leaving) = match (now, self.leaving) {
            (Some(tool), _) => (tool, false),
            (None, Some(tool)) => (tool, true),
            (None, None) => return None,
        };
        let replaced = self.replaced.map(|(tool, since)| {
            (
                tool,
                crate::motion::animate(since, crate::motion::FADE, window),
            )
        });
        Some(IslandFrame {
            tool,
            leaving,
            open,
            replaced,
        })
    }
}

/// An island of tool windows in its slot at the window's `side`, at `frame.open` of its `full`
/// size (its tool's and its borders): the slot takes that share of the room — and of the `gap`
/// before the editor, so a closed island leaves none — the island fills the slot and clips its
/// tool, which keeps its own size, slides with the moving edge and fades in over the first half
/// of the glide. Open, the island lays out as it always did: the resize handles in the gaps show,
/// a drag resizes it at once. A tool switched away from fades out over the new one, inert.
pub(super) fn island_slot(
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
        crate::motion::inert(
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

impl Workspace {
    /// A tool of the left island. The tree is a cached view (see the editor's tab in `render`):
    /// its root style is the panel's own (`FileTreePanel::render`) — but not while it glides or
    /// fades, which the cache wouldn't see. A plugin's window is one too: a frame of something
    /// playing in the tab beside it (FluxGram part 4: a GIF, a sticker) doesn't lay out its list
    /// again (2026-11-18: ~40 % of such a frame).
    pub(super) fn render_left_tool(
        &self,
        tool: LeftTool,
        cached: bool,
        cx: &App,
    ) -> Option<AnyElement> {
        match tool {
            LeftTool::Console => Some(
                div()
                    .flex_none()
                    .w(px(self.left_width.get()))
                    .h_full()
                    .child(self.claude_console.clone())
                    .into_any_element(),
            ),
            // A plugin's window takes the island's width (the tree's and the commit window's); its
            // root fills it (`PluginView::render`, the left island's chrome).
            LeftTool::Plugin(key) => self.plugin_tool_view(key, cx).map(|view| {
                let island = div().flex_none().w(px(self.left_width.get())).h_full();
                if !cached {
                    return island.child(view).into_any_element();
                }
                island
                    .child(AnyView::from(view).cached(StyleRefinement::default().size_full()))
                    .into_any_element()
            }),
            LeftTool::Commit => self
                .commit_panel
                .as_ref()
                .map(|handle| handle.panel.clone().into_any_element()),
            LeftTool::Tree => self.tree_panel().map(|panel| {
                if !cached {
                    return panel.into_any_element();
                }
                AnyView::from(panel)
                    .cached(
                        StyleRefinement::default()
                            .relative()
                            .flex_none()
                            .w(px(self.left_width.get()))
                            .h_full(),
                    )
                    .into_any_element()
            }),
        }
    }

    /// What the island under the editor shows: the Git window over the terminals.
    pub(super) fn bottom_tool(&self) -> Option<BottomTool> {
        if self.git_open && self.git_window.is_some() {
            Some(BottomTool::Git)
        } else {
            self.terminal_open.then_some(BottomTool::Terminal)
        }
    }

    /// A tool window of the island under the editor: a cached view, as the left island's
    /// (`render_left_tool`) — a frame of something playing in a tab (FluxGram part 5: a sticker,
    /// a GIF) doesn't lay the terminals or the Git window out again; their own changes notify
    /// them. Its root is the panel's (`h(height)`, the island's width), `cached` — the island's
    /// height; none while it glides or fades, which the cache wouldn't see.
    pub(super) fn render_bottom_tool(
        &self,
        tool: BottomTool,
        cached: Option<f32>,
    ) -> Option<AnyElement> {
        let view: AnyView = match tool {
            BottomTool::Git => self.git_window.as_ref()?.window.clone().into(),
            BottomTool::Terminal => self.terminal_panel.clone().into(),
        };
        Some(match cached {
            Some(height) => view
                .cached(StyleRefinement::default().w_full().h(px(height)))
                .into_any_element(),
            None => view.into_any_element(),
        })
    }

    /// A tool window of the island on the right: a cached view as the bottom island's; its root
    /// is the panel's (`w(right width)`, full height); `cached` — not while it glides or fades.
    pub(super) fn render_right_tool(&self, tool: RightTool, cached: bool, cx: &App) -> AnyElement {
        let view: Option<AnyView> = match tool {
            RightTool::Plugin(key) => self.plugin_tool_view(key, cx).map(AnyView::from),
        };
        match view {
            Some(view) if cached => view
                .cached(
                    StyleRefinement::default()
                        .flex_none()
                        .w(px(self.right_width.get()))
                        .h_full(),
                )
                .into_any_element(),
            Some(view) => view.into_any_element(),
            None => div().into_any_element(),
        }
    }
}
