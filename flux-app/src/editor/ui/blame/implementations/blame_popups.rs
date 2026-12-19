//! The popups of the column: the commit's message and the menu.

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Corner, Div, FontWeight, MouseDownEvent, Pixels, Point,
    Window, anchored, deferred, div, point, px,
};

use crate::base::context_menu::ContextMenu;
use crate::base::motion;
use crate::base::popup::{POPUP_GAP, WINDOW_MARGIN};
use crate::base::theme::{self, Theme};
use crate::editor::Editor;
use crate::editor::model::blame::date_time;
use crate::editor::ui::blame::{CommitPopup, copy_revision, show_diff, show_in_log};
use crate::i18n::{tr, trf};

const POPUP_WIDTH: f32 = 460.;

// --- Popups ---

/// The gutter's menu and the commit popup, over the editor.
pub fn render(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Vec<AnyElement> {
    // The slot is drawn while there is no menu too: a menu that closed fades out.
    let menu = editor.blame.menu.as_ref();
    let mut elements = vec![ContextMenu::slot(
        "blame-menu",
        menu.map(|menu| (&menu.menu, menu.position)),
    )];
    elements.extend(render_popup(editor, window, cx));
    elements
}

/// The commit popup beside the line under the mouse. It grows out of the line; moved to another
/// commit, it glides there and its content fades in; closed, it fades out.
fn render_popup(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Vec<AnyElement> {
    let open = editor
        .blame
        .annotations
        .as_ref()
        .and_then(|annotations| annotations.popup.clone())
        .and_then(|popup| Some((place(editor, &popup)?, popup)));
    let scroll = editor.scroll.y;
    let Some(annotations) = editor.blame.annotations.as_mut() else {
        return Vec::new();
    };
    let leaving = annotations.popup_motion.frame(
        open.as_ref()
            .map(|(position, popup)| (popup, f32::from(position.y) + scroll)),
        |a, b| a.commit == b.commit,
        window,
    );
    let fade = annotations.popup_motion.content(window);
    let offset = annotations.popup_motion.offset(window);
    let mut elements = Vec::new();
    if let Some((popup, progress)) = leaving
        && let Some(position) = place(editor, &popup)
        && let Some(panel) = panel(editor, &popup, None, cx)
    {
        let panel = motion::inert(motion::leaving_from(panel, progress, position));
        // Its own ids: the popup of another commit may be open beside it.
        elements.push(overlay(
            position,
            div().id("blame-popup-leaving").child(panel),
        ));
    }
    if let Some((position, popup)) = open
        && let Some(panel) = panel(editor, &popup, Some(fade), cx)
    {
        let position = point(position.x, position.y + px(offset));
        let panel = motion::Appear::pop((0., 0.)).apply_from("blame-popup-pop", position, panel);
        elements.push(overlay(position, panel));
    }
    elements
}

/// Where the popup of the line stands: right of the column, level with the line; `None` while the
/// line is out of view.
pub(in crate::editor::ui::blame) fn place(
    editor: &Editor,
    popup: &CommitPopup,
) -> Option<Point<Pixels>> {
    let column = editor.blame.column?;
    let layout = editor.layout.as_ref()?;
    let top = layout.line_top(popup.line);
    if top < column.top() || top > column.bottom() {
        return None;
    }
    Some(point(column.right() + px(POPUP_GAP), top))
}

/// A popup over the window at `position`, kept inside it.
fn overlay(position: Point<Pixels>, panel: impl IntoElement) -> AnyElement {
    deferred(
        anchored()
            .anchor(Corner::TopLeft)
            .position(position)
            .snap_to_window_with_margin(px(WINDOW_MARGIN))
            .child(panel),
    )
    .with_priority(1)
    .into_any_element()
}

/// The popup's panel. `fade`: how far its content has faded in (taking another commit's place);
/// `None` — a popup leaving, without the listeners that would act on the mouse anywhere.
fn panel(
    editor: &Editor,
    popup: &CommitPopup,
    fade: Option<f32>,
    cx: &mut Context<Editor>,
) -> Option<gpui::Stateful<Div>> {
    let annotations = editor.blame.annotations.as_ref()?;
    let commit = annotations.commits.get(popup.commit)?;
    let ui = Theme::ui(cx);
    let index = popup.commit;
    let message = annotations
        .messages
        .get(&index)
        .cloned()
        .unwrap_or_else(|| commit.summary.clone());
    let short: String = commit.oid.chars().take(8).collect();
    let link = |id: &'static str, label: &'static str| {
        div()
            .id(id)
            .cursor_pointer()
            .text_color(ui.accent_text)
            .hover(|style| style.underline())
            .child(label)
    };
    let header = div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .font_family(theme::code_font())
                .text_color(ui.accent_text)
                .child(short),
        )
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .child(commit.author.clone()),
        )
        .child(
            div()
                .flex_1()
                .text_color(ui.dim)
                .child(date_time(commit.author_time)),
        );
    let email = (!commit.author_email.is_empty()).then(|| {
        div()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.dim)
            .child(commit.author_email.clone())
    });
    let path_note = (commit.path != annotations.relative).then(|| {
        div()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.dim)
            .child(trf("In {0}", &[&commit.path]))
    });
    let body = div()
        .id("blame-message")
        .max_h(px(220.))
        .overflow_y_scroll()
        .text_color(ui.foreground)
        .whitespace_normal()
        .child(message);
    let footer = div()
        .flex()
        .gap_3()
        .text_size(px(theme::TEXT_SM))
        .child(
            link("blame-show-in-log", tr("Show in Git Log")).on_click(cx.listener(
                move |editor, _: &ClickEvent, window, cx| show_in_log(editor, index, window, cx),
            )),
        )
        .child(
            link("blame-show-diff", tr("Show Diff")).on_click(cx.listener(
                move |editor, _: &ClickEvent, window, cx| {
                    if let Some(annotations) = editor.blame.annotations.as_mut() {
                        annotations.popup = None;
                    }
                    show_diff(editor, index, window, cx)
                },
            )),
        )
        .child(link("blame-copy", tr("Copy Revision Number")).on_click(
            cx.listener(move |editor, _: &ClickEvent, _, cx| copy_revision(editor, index, cx)),
        ));
    let content = div()
        .flex()
        .flex_col()
        .gap_1p5()
        .opacity(fade.unwrap_or(1.))
        .child(header)
        .children(email)
        .children(path_note)
        .child(div().h(px(1.)).bg(ui.divider))
        .child(body)
        .child(footer);
    let panel = crate::base::popup::panel(ui)
        .id("blame-popup")
        .occlude()
        .w(px(POPUP_WIDTH))
        .p_3()
        .flex()
        .flex_col()
        .child(content);
    if fade.is_none() {
        return Some(panel);
    }
    Some(
        panel
            .on_hover(cx.listener(|editor, hovered: &bool, _, cx| {
                if let Some(annotations) = editor.blame.annotations.as_mut() {
                    annotations.popup_hovered = *hovered;
                    if !*hovered && annotations.hovered.is_none() {
                        annotations.popup = None;
                        cx.notify();
                    }
                }
            }))
            .on_mouse_down_out(cx.listener(|editor, _: &MouseDownEvent, _, cx| {
                if let Some(annotations) = editor.blame.annotations.as_mut()
                    && annotations.popup.take().is_some()
                {
                    cx.notify();
                }
            })),
    )
}
