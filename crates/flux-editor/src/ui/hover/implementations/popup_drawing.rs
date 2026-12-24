//! Drawing the popup: its place, its parts.

use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Corner, DispatchPhase, Div, MouseMoveEvent, Pixels, Point, Window,
    anchored, canvas, deferred, div, point, px,
};

use crate::Editor;
use crate::ui::hover::{Content, Shown, is_visible, problem_sections, render_link, watch_mouse};
use crate::ui::popup::documentation;
use flux_base::i18n::tr;
use flux_base::motion;
use flux_base::popup::{self, POPUP_GAP, Side, WINDOW_MARGIN};
use flux_base::theme::Theme;

const MAX_WIDTH: f32 = 520.;

const MAX_HEIGHT: f32 = 360.;

/// The popup goes below its line if there is this much room there (or more than above).
const MIN_ROOM_BELOW: f32 = 160.;

/// The popup's text starts this far right of its left edge (border + padding): the popup is
/// shifted left by it, so the text lines up with the symbol.
const TEXT_INSET: f32 = 14.;

/// The link under the mouse, and the popup below the symbol's line (above it when there is no
/// room below).
pub fn render(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Vec<AnyElement> {
    let link = render_link(editor, window, cx);
    link.into_iter()
        .chain(render_popup(editor, window, cx))
        .collect()
}

/// The popup to draw this frame, if it is visible, and its y in the document (the scroll added).
fn shown_popup(editor: &mut Editor, window: &Window) -> Option<(Shown, f32)> {
    if !is_visible(editor, window) {
        return None;
    }
    let popup = editor.hover.popup.as_ref()?;
    let anchor = crate::popup::anchor(editor, popup.range.start)?;
    if editor.autoscroll.is_some() {
        window.request_animation_frame();
    }
    let (above, below) = popup::space(&anchor, window.viewport_size().height);
    let side = if below >= px(MIN_ROOM_BELOW) || below > above {
        Side::Below
    } else {
        Side::Above
    };
    let room = match side {
        Side::Above => above,
        Side::Below => below,
    };
    let x = anchor.x - px(TEXT_INSET);
    let (corner, y) = match side {
        Side::Below => (Corner::TopLeft, anchor.line_bottom + px(POPUP_GAP)),
        Side::Above => (Corner::BottomLeft, anchor.line_top - px(POPUP_GAP)),
    };
    let key = (
        popup.id,
        popup.link_blocks.len(),
        popup.diagnostics.len(),
        popup.blocks.len(),
        popup.fixes.iter().flatten().count() + usize::from(popup.loading),
    );
    let content = match &editor.hover.content {
        Some(content) if content.key == key => content.clone(),
        _ => Rc::new(Content {
            key,
            link_blocks: popup.link_blocks.clone(),
            diagnostics: popup.diagnostics.clone(),
            fixes: popup.fixes.clone(),
            blocks: popup.blocks.clone(),
            loading: popup.loading,
            blocks_since: popup.blocks_since,
            link_since: popup.link_since,
        }),
    };
    editor.hover.content = Some(content.clone());
    let document_y = f32::from(anchor.line_top) + editor.scroll.y;
    let shown = Shown {
        content,
        corner,
        position: point(x, y),
        max_height: room.min(px(MAX_HEIGHT)),
    };
    Some((shown, document_y))
}

/// The popup, and the one that closed fading out. It grows out of its symbol: from its bottom left
/// corner above the line, its top left below; the server's answer filling it later keeps the same
/// popup — the new part fades in as the popup's height glides to it. F2 / ⇧F2 glide it to the next
/// problem, its content crossfading. Closed, it fades out (an edit hides it at once).
fn render_popup(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Vec<AnyElement> {
    let open = shown_popup(editor, window);
    if open.is_none() {
        editor.hover.content = None;
    }
    let leaving = editor.hover.motion.frame(
        open.as_ref().map(|(shown, y)| (shown, *y)),
        |a, b| a.content.key.0 == b.content.key.0,
        window,
    );
    let mut elements = Vec::new();
    if let Some((shown, progress)) = leaving {
        let panel = panel(editor, &shown, None, window, cx);
        let panel = motion::inert(motion::leaving_from(panel, progress, shown.position));
        // Its own ids: the next popup may be open beside it.
        elements.push(overlay(
            shown.corner,
            shown.position,
            div().id("hover-leaving").child(panel),
        ));
    }
    if let Some((shown, _)) = open {
        let fade = editor.hover.motion.content(window);
        let offset = editor.hover.motion.offset(window);
        let position = point(shown.position.x, shown.position.y + px(offset));
        let panel = panel(editor, &shown, Some(fade), window, cx);
        let panel = motion::Appear::pop((0., 0.)).apply_from("hover-pop", position, panel);
        elements.push(overlay(shown.corner, position, panel));
    }
    elements
}

/// A popup over the window at `position`, kept inside it.
fn overlay(corner: Corner, position: Point<Pixels>, panel: impl IntoElement) -> AnyElement {
    deferred(
        anchored()
            .anchor(corner)
            .position(position)
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(panel),
    )
    .with_priority(1)
    .into_any_element()
}

/// The popup's panel. `fade`: how far its content has faded in (taking another popup's place);
/// `None` — a popup leaving, without the mouse watcher.
pub(in crate::ui::hover) fn panel(
    editor: &Editor,
    shown: &Shown,
    fade: Option<f32>,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Div {
    let content = &shown.content;
    let id = content.key.0;
    let mut problems = problem_sections(editor, content, cx);
    let theme = Theme::get(cx);
    let ui = theme.ui;
    // A part that came later fades in.
    let arriving = |since: Option<Instant>, element: AnyElement| match since {
        Some(since) if motion::running(since, motion::FADE) => div()
            .opacity(motion::animate(since, motion::FADE, window))
            .child(element)
            .into_any_element(),
        _ => element,
    };
    let mut sections = Vec::new();
    if !content.link_blocks.is_empty() {
        let link = documentation(&content.link_blocks, theme).into_any_element();
        sections.push(arriving(content.link_since, link));
    }
    sections.append(&mut problems);
    if !content.blocks.is_empty() {
        let blocks = documentation(&content.blocks, theme).into_any_element();
        sections.push(arriving(content.blocks_since, blocks));
    } else if content.loading {
        let loading = div().text_color(ui.text_muted).child(tr("Loading…"));
        sections.push(loading.into_any_element());
    }
    // The parts one under another (blocks: a flex column would let a long line out of the width), a line from edge to edge between them.
    let body = div()
        .id(("hover", id))
        .max_w(px(MAX_WIDTH))
        .max_h(shown.max_height)
        .overflow_y_scroll()
        .when_some(fade, |body, fade| body.opacity(fade))
        .children(sections.into_iter().enumerate().map(|(index, section)| {
            div()
                .px(px(13.))
                .py(px(10.))
                .when(index > 0, |part| part.border_t_1().border_color(ui.divider))
                .child(section)
        }));
    let panel = popup::panel(ui)
        .occlude()
        .child(motion::glide_height("hover-height", body));
    if fade.is_none() {
        return panel;
    }
    // The mouse is watched over the whole window while the popup is shown: leaving the text and
    // the popup hides it, even if the mouse never moves over the text again.
    let editor_entity = cx.entity();
    let Some(text_bounds) = editor.layout.as_ref().map(|layout| layout.text_bounds) else {
        return panel;
    };
    let watcher = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let over_popup = bounds.contains(&event.position);
                let over_text = text_bounds.contains(&event.position);
                editor_entity.update(cx, |editor, cx| {
                    watch_mouse(editor, over_popup, over_text, cx)
                });
            });
        },
    )
    .absolute()
    .inset_0();
    panel.child(watcher)
}
