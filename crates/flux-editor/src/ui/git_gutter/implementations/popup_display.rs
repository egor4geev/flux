//! The popup of a change: opening, placing, stepping, hiding it.

use std::ops::Range;
use std::rc::Rc;

use flux_git::HunkKind;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, ClipboardItem, Context, Corner, Div, HighlightStyle, KeyContext,
    MouseDownEvent, Pixels, Point, Stateful, StyledText, Window, anchored, deferred, div, point,
    px,
};

use crate::Editor;
use crate::ui::git_gutter::{
    ChangePopup, Place, RollbackLines, cursor_lines, display_lines, go_to_change, line_char,
    line_span, rollback, touches,
};
use crate::ui::popup::card;
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;
use flux_base::popup::{self, Anchor, POPUP_GAP, Side, WINDOW_MARGIN};
use flux_base::theme::{self, Theme, UiColors};
use flux_base::{components as ui, motion};

/// The popup: at most this many lines of the old text are shown (it scrolls), this wide at most.
const POPUP_MAX_LINES: usize = 12;

const POPUP_WIDTH: f32 = 520.;

const POPUP_LINE_HEIGHT: f32 = 19.;

const POPUP_TOOLBAR_HEIGHT: f32 = 30.;

/// The padding of the previous text, above and below it.
const POPUP_TEXT_PADDING: f32 = 7.;

// --- The change popup ---

/// Adds `showing_change` to the editor's key context while the popup is shown (Esc hides it).
pub fn extend_key_context(editor: &Editor, context: &mut KeyContext) {
    if editor.git.popup.is_some() {
        context.add("showing_change");
    }
}

/// Shows the popup of the change at `index`.
pub(in crate::ui::git_gutter) fn open_popup(
    editor: &mut Editor,
    index: usize,
    cx: &mut Context<Editor>,
) {
    let (Some(base), Some(hunk)) = (
        editor.git.base.clone(),
        editor.git.hunks.get(index).cloned(),
    ) else {
        return;
    };
    let old_raw = line_span(&base, hunk.old.clone()).to_string();
    let old_text = display_lines(&old_raw);
    let changed = match hunk.kind() {
        HunkKind::Modified => {
            let text = editor.document.text();
            let start = line_char(text, hunk.new.start);
            let end = line_char(text, hunk.new.end);
            let new_raw = text.slice(start..end).to_string().replace("\r\n", "\n");
            flux_git::diff_words(&old_text, &display_lines(&new_raw)).0
        }
        _ => Vec::new(),
    };
    editor.git.popup = Some(Rc::new(ChangePopup {
        hunk,
        number: index + 1,
        total: editor.git.hunks.len(),
        old_text,
        old_raw,
        changed,
    }));
    cx.notify();
}

/// The popup of the change under the cursor (the palette's "Show Change").
pub(in crate::ui::git_gutter) fn show_at_cursor(editor: &mut Editor, cx: &mut Context<Editor>) {
    let lines = cursor_lines(editor);
    let text = editor.document.text().clone();
    let hunks = editor.git.exact_hunks(&text);
    match hunks
        .iter()
        .position(|hunk| touches(hunk, lines.0, lines.1))
    {
        Some(index) => open_popup(editor, index, cx),
        None => editor.show_status(tr("No changes at the cursor").into(), cx),
    }
}

pub(in crate::ui::git_gutter) fn hide_popup(editor: &mut Editor, cx: &mut Context<Editor>) {
    if editor.git.popup.take().is_some() {
        cx.notify();
    }
}

/// The popup under the change (above it when there is no room), at the left edge of the text: a
/// toolbar, then the lines the change replaced. It grows out of its change; Previous / Next glide
/// it to the next one, its lines crossfading; closed, it fades out.
pub fn render(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Vec<AnyElement> {
    let open = editor.git.popup.clone().and_then(|popup| {
        let place = place(editor, &popup, window)?;
        Some((popup, place))
    });
    let scroll = editor.scroll.y;
    let leaving = editor.git.popup_motion.frame(
        open.as_ref()
            .map(|(popup, place)| (popup, f32::from(place.line_y) + scroll)),
        |a, b| a.hunk == b.hunk,
        window,
    );
    let mut elements = Vec::new();
    if let Some((popup, progress)) = leaving
        && let Some(place) = place(editor, &popup, window)
    {
        let panel = panel(&popup, &place, None, window, cx);
        let position = place.position;
        let panel = motion::inert(motion::leaving_from(panel, progress, position));
        elements.push(overlay(
            place.corner,
            position,
            // Its own ids: the next popup may be open beside it.
            div().id("change-popup-leaving").child(panel),
        ));
    }
    if let Some((popup, place)) = open {
        let fade = editor.git.popup_motion.content(window);
        let offset = editor.git.popup_motion.offset(window);
        let panel = panel(&popup, &place, Some(fade), window, cx);
        let position = point(place.position.x, place.position.y + px(offset));
        let panel = motion::Appear::pop((0., 0.)).apply_from("change-popup-pop", position, panel);
        elements.push(overlay(place.corner, position, panel));
    }
    elements
}

pub(in crate::ui::git_gutter) fn place(
    editor: &Editor,
    popup: &ChangePopup,
    window: &Window,
) -> Option<Place> {
    let layout = editor.layout.as_ref()?;
    let bounds = layout.text_bounds;
    let top = layout.line_top(popup.hunk.new.start as usize);
    let bottom = layout.bottom_before(popup.hunk.new.end as usize);
    // The change scrolled out of view: the popup waits for it.
    if bottom < bounds.top() || top > bounds.bottom() {
        return None;
    }
    let anchor = Anchor {
        x: bounds.left(),
        line_top: top.max(bounds.top()),
        line_bottom: bottom.min(bounds.bottom()),
    };
    let lines = popup.old_text.lines().count().clamp(1, POPUP_MAX_LINES);
    let height = px(POPUP_TOOLBAR_HEIGHT + lines as f32 * POPUP_LINE_HEIGHT + 32.);
    let (side, room) = popup::side(&anchor, height, window.viewport_size().height, Side::Below);
    let (corner, y) = match side {
        Side::Below => (Corner::TopLeft, anchor.line_bottom + px(POPUP_GAP)),
        Side::Above => (Corner::BottomLeft, anchor.line_top - px(POPUP_GAP)),
    };
    Some(Place {
        line_y: top,
        corner,
        position: point(anchor.x, y),
        room,
    })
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

/// The popup's panel. `fade`: how far its lines have faded in (taking another change's place);
/// `None` — a popup leaving, without the listeners that would act on the mouse anywhere.
fn panel(
    popup: &ChangePopup,
    place: &Place,
    fade: Option<f32>,
    window: &Window,
    cx: &mut Context<Editor>,
) -> Div {
    let ui = Theme::ui(cx);
    let content = fade.unwrap_or(1.);
    let width = POPUP_WIDTH.min(f32::from(window.viewport_size().width) - 2. * WINDOW_MARGIN);
    card(ui)
        .p(px(4.))
        .w(px(width))
        .when(fade.is_some(), |panel| {
            panel.on_mouse_down_out(
                cx.listener(|editor, _: &MouseDownEvent, _, cx| hide_popup(editor, cx)),
            )
        })
        .child(toolbar(popup, content, cx))
        .child(previous_text(popup, place.room, ui).opacity(content))
}

/// Around the changes, which of them this one is, and what to do with it.
fn toolbar(popup: &ChangePopup, content: f32, cx: &mut Context<Editor>) -> Div {
    let ui = Theme::ui(cx);
    let button = |id: &'static str, name: IconName, label: &'static str, keys| {
        ui::icon_button(id, name, ui).tooltip(ui::tooltip(label, keys))
    };
    let rollback_keys = ui::shortcut_for(&RollbackLines, cx);
    let diff_keys = ui::shortcut_for(&flux_git_store::actions::ShowDiff, cx);
    div()
        .flex_none()
        .h(px(POPUP_TOOLBAR_HEIGHT))
        .flex()
        .items_center()
        .gap(px(1.))
        .child(
            button(
                "change-previous",
                IconName::ArrowUp,
                tr("Previous Change"),
                Some("⇧F7".into()),
            )
            .on_click(cx.listener(|editor, _: &ClickEvent, _, cx| step_popup(editor, false, cx))),
        )
        .child(
            button(
                "change-next",
                IconName::ArrowDown,
                tr("Next Change"),
                Some("F7".into()),
            )
            .on_click(cx.listener(|editor, _: &ClickEvent, _, cx| step_popup(editor, true, cx))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pl(px(6.))
                .text_size(px(11.5))
                .text_color(ui.text_muted)
                .opacity(content)
                .child(trf("{0} of {1}", &[&popup.number, &popup.total])),
        )
        .child(
            button(
                "change-rollback",
                IconName::Rollback,
                tr("Rollback"),
                rollback_keys,
            )
            .on_click(cx.listener(|editor, _: &ClickEvent, _, cx| {
                if let Some(popup) = editor.git.popup.take() {
                    rollback(editor, std::slice::from_ref(&popup.hunk), cx);
                }
            })),
        )
        .child(
            button("change-diff", IconName::Diff, tr("Show Diff"), diff_keys).on_click(
                cx.listener(|editor, _: &ClickEvent, window, cx| {
                    hide_popup(editor, cx);
                    window.dispatch_action(Box::new(flux_git_store::actions::ShowDiff), cx);
                }),
            ),
        )
        .when(!popup.old_raw.is_empty(), |toolbar| {
            toolbar.child(
                button(
                    "change-copy",
                    IconName::Copy,
                    tr("Copy the previous text"),
                    None,
                )
                .on_click(cx.listener(|editor, _: &ClickEvent, _, cx| {
                    if let Some(popup) = editor.git.popup.take() {
                        cx.write_to_clipboard(ClipboardItem::new_string(popup.old_raw.clone()));
                        cx.notify();
                    }
                })),
            )
        })
}

/// The lines the change replaced or took away, the changed words of them stronger; for new lines —
/// that they are new.
fn previous_text(popup: &ChangePopup, room: Pixels, ui: UiColors) -> Stateful<Div> {
    let text = div()
        .id("change-old-text")
        .mt(px(4.))
        .px(px(9.))
        .py(px(POPUP_TEXT_PADDING))
        .rounded(px(7.))
        .line_height(px(POPUP_LINE_HEIGHT))
        .text_size(px(12.));
    if popup.hunk.kind() == HunkKind::Added {
        return text
            .bg(ui.hover)
            .text_color(ui.text_muted)
            .child(tr("New lines"));
    }
    let highlights: Vec<(Range<usize>, HighlightStyle)> = popup
        .changed
        .iter()
        .filter(|range| range.end <= popup.old_text.len())
        .map(|range| {
            let style = HighlightStyle {
                background_color: Some(ui.diff_deleted_word),
                ..Default::default()
            };
            (range.clone(), style)
        })
        .collect();
    let height = POPUP_MAX_LINES as f32 * POPUP_LINE_HEIGHT + 2. * POPUP_TEXT_PADDING;
    text.max_h(room.min(px(height)))
        .overflow_scroll()
        .bg(ui.diff_deleted_bg)
        .font_family(theme::code_font())
        .whitespace_nowrap()
        .child(StyledText::new(popup.old_text.clone()).with_highlights(highlights))
}

/// Previous / Next in the popup: the cursor goes to that change and the popup shows it.
pub(in crate::ui::git_gutter) fn step_popup(
    editor: &mut Editor,
    forward: bool,
    cx: &mut Context<Editor>,
) {
    if let Some(index) = go_to_change(editor, forward, cx) {
        open_popup(editor, index, cx);
    }
}
