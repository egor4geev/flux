//! Drawing code blocks: the chat's under a header, a page's, and the plain ones.

use std::cell::RefCell;
use std::time::Instant;

use flux_core::Rope;
use gpui::prelude::*;
use gpui::{AnyElement, ClipboardItem, ElementId, StyledText, TextRun, div, font, px};

use crate::api::CodeBlock;
use crate::components::{self as ui, RADIUS_MD, RADIUS_SM};
use crate::display::{display_line, text_runs};
use crate::motion::{self, TransitionExt};
use crate::selection::{Collect, Joint};
use crate::theme::{self, Theme, UiColors};
use crate::ui::markdown::Marks;

/// A code block of the chat: a card with a header — the language (or "code") and a copy button —
/// over the code.
pub(in crate::ui::markdown) fn chat_code_block(
    code: &CodeBlock,
    theme: &Theme,
    id: ElementId,
    marks: Option<&Marks>,
    select: Option<&Collect>,
) -> AnyElement {
    let ui = theme.ui;
    let text = code.text.clone();
    let language = code
        .language
        .clone()
        .unwrap_or_else(|| crate::i18n::tr("code").to_string());
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .my(px(2.))
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(UiColors::tint(ui.foreground, 0.09))
        .bg(UiColors::tint(ui.foreground, 0.035))
        .child(
            div()
                .h(px(28.))
                .pl(px(10.))
                .pr(px(3.))
                .flex()
                .items_center()
                .border_b_1()
                .border_color(ui.divider)
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.dim)
                .child(div().flex_1().min_w_0().child(language))
                .child(copy_button(id, text, ui)),
        )
        .child(
            div()
                .min_w_0()
                .px(px(10.))
                .py(px(8.))
                .text_size(px(12.5))
                .line_height(px(19.))
                .child(code_text(code, theme, marks, select)),
        )
        .into_any_element()
}

/// A code block of a document's page: the code alone, its long lines scrolling sideways, and a copy
/// button that comes with the mouse.
pub fn page_code_block(code: &CodeBlock, theme: &Theme, id: ElementId) -> AnyElement {
    let ui = theme.ui;
    let mut lines = div()
        .id(ElementId::NamedChild(Box::new(id.clone()), "code".into()))
        .flex()
        .px(px(14.))
        .py(px(11.))
        .overflow_x_scroll()
        .text_size(px(12.5))
        .line_height(px(20.))
        .whitespace_nowrap()
        .child(div().flex_none().child(code_text(code, theme, None, None)));
    // The wheel stays the page's.
    lines.style().restrict_scroll_to_axis = Some(true);
    div()
        .group("page-code")
        .relative()
        .min_w_0()
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(ui.divider)
        .bg(ui.hover)
        .child(lines)
        .child(
            div()
                .absolute()
                .top(px(7.))
                .right(px(7.))
                .rounded(px(RADIUS_SM))
                .bg(ui.editor)
                .invisible()
                .group_hover("page-code", |button| button.visible())
                .child(copy_button(id, code.text.clone(), ui)),
        )
        .into_any_element()
}

thread_local! {
    /// The copy button of a code block clicked last, and when: it shows a check for a moment.
    static COPIED: RefCell<Option<(ElementId, Instant)>> = const { RefCell::new(None) };
}

/// The copy button of a code block: a click copies the code and the icon crossfades to a
/// check ([`motion::FADE`]), back after [`ui::COPIED_FOR`] as the other Copy buttons — one redraw
/// then, no frames in between. The block is drawn by a function, not a view: no [`ui::Copied`] to
/// keep, the last click is the thread's.
fn copy_button(id: ElementId, text: String, ui: crate::theme::UiColors) -> impl IntoElement {
    use crate::icons::{IconName, icon};
    let copied = COPIED.with_borrow(|copied| {
        copied
            .as_ref()
            .is_some_and(|(copied, since)| *copied == id && since.elapsed() < ui::COPIED_FOR)
    });
    let (clicked, transition) = (id.clone(), id.clone());
    div()
        .id(id)
        .group("code-copy")
        .flex_none()
        .size(px(22.))
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .active(move |style| motion::press(style.bg(ui.pressed)))
        .tooltip(ui::tooltip(crate::i18n::tr("Copy"), None))
        .on_click(move |_, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            COPIED.with_borrow_mut(|copied| *copied = Some((clicked.clone(), Instant::now())));
            window.refresh();
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor().timer(ui::COPIED_FOR).await;
                    cx.update(|window, _| window.refresh()).ok();
                })
                .detach();
        })
        // Keyed by the block: a message's code blocks share their parent's id scope.
        .with_transition(
            transition,
            if copied { 1. } else { 0. },
            motion::FADE,
            move |button, value: f32| {
                button
                    .child(
                        icon(IconName::Copy, ui.text_muted)
                            .size(px(15.))
                            .group_hover("code-copy", move |style| style.text_color(ui.foreground))
                            .opacity(1. - value),
                    )
                    .child(
                        icon(IconName::Check, ui.success)
                            .absolute()
                            .size(px(15.))
                            .opacity(value),
                    )
            },
        )
}

pub(in crate::ui::markdown) fn code_block(
    code: &CodeBlock,
    theme: &Theme,
    select: Option<&Collect>,
) -> AnyElement {
    let ui = theme.ui;
    div()
        .px_2()
        .py_1p5()
        .rounded(px(RADIUS_SM))
        .bg(UiColors::tint(ui.foreground, 0.04))
        .font_family(theme::code_font())
        .child(code_text(code, theme, None, select))
        .into_any_element()
}

/// A code block's text with its syntax colors, in the code font (search matches marked; selectable
/// with `select`).
fn code_text(
    code: &CodeBlock,
    theme: &Theme,
    marks: Option<&Marks>,
    select: Option<&Collect>,
) -> AnyElement {
    let ui = theme.ui;
    let text = Rope::from_str(&code.text);
    let base = TextRun {
        len: 0,
        font: font(theme::code_font()),
        color: ui.foreground,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let mut display = String::with_capacity(code.text.len());
    let mut runs = Vec::with_capacity(text.len_lines().saturating_mul(2));
    for line in 0..text.len_lines() {
        if line > 0 {
            display.push('\n');
            runs.push(TextRun {
                len: 1,
                ..base.clone()
            });
        }
        let (line_text, char_to_byte) = display_line(&text, line);
        let spans = code.highlights.get(line).map_or(&[][..], Vec::as_slice);
        runs.extend(text_runs(spans, &char_to_byte, &base, |h| {
            theme.syntax_style(h)
        }));
        display.push_str(&line_text);
    }
    let runs = match marks {
        Some(marks) => marks.mark(&display, runs),
        None => runs,
    };
    let Some(select) = select else {
        return StyledText::new(display).with_runs(runs).into_any_element();
    };
    let (index, runs) = select.text(&display, runs, Joint::Block, None);
    let styled = StyledText::new(display).with_runs(runs);
    let layout = styled.layout().clone();
    select.wrap(index, &layout, styled.into_any_element())
}
