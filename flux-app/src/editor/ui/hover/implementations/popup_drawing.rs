//! Drawing the popup: its place, its blocks, the problem's actions.

use std::rc::Rc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Corner, DispatchPhase, Div, MouseMoveEvent, Pixels, Point, Window,
    anchored, canvas, deferred, div, point, px,
};

use crate::base::icons::{IconName, icon};
use crate::base::popup::{self, POPUP_GAP, Side, WINDOW_MARGIN};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, markdown, motion};
use crate::editor::diagnostics::{Diagnostic, Severity};
use crate::editor::ui::hover::{Content, Shown, is_visible, render_link, watch_mouse};
use crate::editor::{Editor, code_actions};
use crate::i18n::tr;

const MAX_WIDTH: f32 = 560.;

const MAX_HEIGHT: f32 = 360.;

/// The popup goes above its line if there is this much room there (or more than below).
const MIN_ROOM_ABOVE: f32 = 160.;

/// The popup's text starts this far right of its left edge (border + padding): the popup is
/// shifted left by it, so the text lines up with the symbol.
const TEXT_INSET: f32 = 13.;

/// The link under the mouse, and the popup above the symbol's line (below it when there is no
/// room above).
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
    let anchor = crate::editor::popup::anchor(editor, popup.range.start)?;
    if editor.autoscroll.is_some() {
        window.request_animation_frame();
    }
    let (above, below) = popup::space(&anchor, window.viewport_size().height);
    let side = if above >= px(MIN_ROOM_ABOVE) || above > below {
        Side::Above
    } else {
        Side::Below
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
    );
    let content = match &editor.hover.content {
        Some(content) if content.key == key => content.clone(),
        _ => Rc::new(Content {
            key,
            link_blocks: popup.link_blocks.clone(),
            diagnostics: popup.diagnostics.clone(),
            blocks: popup.blocks.clone(),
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
pub(in crate::editor::ui::hover) fn panel(
    editor: &Editor,
    shown: &Shown,
    fade: Option<f32>,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Div {
    let content = &shown.content;
    let id = content.key.0;
    let actions = problem_actions(editor, id, &content.diagnostics, cx);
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
    let link = (!content.link_blocks.is_empty()).then(|| {
        arriving(
            content.link_since,
            markdown::render(&content.link_blocks, ui.foreground, theme).into_any_element(),
        )
    });
    let blocks = (!content.blocks.is_empty()).then(|| {
        arriving(
            content.blocks_since,
            markdown::render(&content.blocks, ui.foreground, theme).into_any_element(),
        )
    });
    let body = div()
        .id(("hover", id))
        .max_w(px(MAX_WIDTH))
        .max_h(shown.max_height)
        .overflow_y_scroll()
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .when_some(fade, |body, fade| body.opacity(fade))
        .when_some(link, |body, link| {
            body.child(link).when(
                !content.diagnostics.is_empty() || !content.blocks.is_empty(),
                |body| body.child(ui::divider(ui)),
            )
        })
        .children(content.diagnostics.iter().map(|d| diagnostic_row(d, ui)))
        .children(actions)
        .when(
            !content.diagnostics.is_empty() && !content.blocks.is_empty(),
            |body| body.child(ui::divider(ui)),
        )
        .children(blocks);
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

/// Under the problems: "Fix with Claude" (while Claude Code is on and the document is a file) and
/// "More actions… ⌥↵" — the context actions at the problem (the caret goes there first).
fn problem_actions(
    editor: &Editor,
    id: usize,
    diagnostics: &[Diagnostic],
    cx: &mut Context<Editor>,
) -> Option<AnyElement> {
    let problems: Vec<&Diagnostic> = diagnostics
        .iter()
        .filter(|d| d.severity != Severity::Hint)
        .collect();
    let first = problems.first()?;
    let ui = Theme::ui(cx);
    let link = |name: &'static str| {
        div()
            .id((name, id))
            .flex()
            .items_center()
            .gap_1()
            .px_1()
            .py_0p5()
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .text_color(ui.accent_text)
            .hover(move |style| style.bg(ui.hover))
    };
    let fix = editor
        .document
        .path()
        .map(|path| path.to_path_buf())
        .map(
            |path| match crate::base::agent_registry::default_enabled_factory(cx) {
                Some(factory) => {
                    let desc = factory.descriptor();
                    let glyph = crate::base::icons::agent_icon_name(&desc.icon);
                    let brand = crate::base::icons::agent_brand_color(desc, ui);
                    let label = crate::agents::actions::label_for(
                        crate::agents::actions::Ask::Fix,
                        &desc.name,
                    );
                    let action = crate::agents::actions::FixProblemsWithClaude {
                        path,
                        problems: problems
                            .iter()
                            .map(|d| crate::agents::actions::Problem::of(d, editor))
                            .collect(),
                    };
                    link("hover-fix-with-claude")
                        .child(crate::base::icons::glyph(glyph, brand, 13.))
                        .child(label)
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(Box::new(action.clone()), cx)
                        })
                }
                None => link("hover-fix-with-claude")
                    .child(icon(IconName::Agents, ui.text_muted).size(px(13.)))
                    .child(tr("Connect an agent…"))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(crate::agents::OpenSettings), cx)
                    }),
            },
        );
    let start = first.range.start;
    let more = link("hover-more-actions")
        .child(tr("More actions…"))
        .child(ui::keys("⌥↵", ui))
        .on_click(cx.listener(move |editor, _, window, cx| {
            editor.hover.popup = None;
            editor.select_range(start..start, cx);
            window.dispatch_action(Box::new(code_actions::ShowContextActions), cx);
        }));
    Some(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .ml(px(-4.))
            .text_size(px(theme::TEXT_SM))
            .children(fix)
            .child(more)
            .into_any_element(),
    )
}

fn diagnostic_row(diagnostic: &Diagnostic, ui: UiColors) -> impl IntoElement {
    let name = match diagnostic.severity {
        Severity::Error => IconName::Error,
        Severity::Warning => IconName::Warning,
        Severity::Info | Severity::Hint => IconName::Info,
    };
    let color = diagnostic.severity.color(&ui).unwrap_or(ui.dim);
    let source = match (&diagnostic.source, &diagnostic.code) {
        (Some(source), Some(code)) => Some(format!("{source}({code})")),
        (Some(source), None) => Some(source.clone()),
        (None, Some(code)) => Some(code.clone()),
        (None, None) => None,
    };
    div()
        .flex()
        .items_start()
        .gap_2()
        .child(icon(name, color).size(px(14.)).mt(px(2.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(diagnostic.message.clone())
                .children(source.map(|source| {
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(source)
                })),
        )
}
