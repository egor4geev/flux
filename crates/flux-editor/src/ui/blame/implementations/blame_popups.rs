//! The popups of the column: the commit's message and the menu.

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Corner, Div, FontWeight, MouseDownEvent, Pixels, Point,
    Window, anchored, deferred, div, point, px,
};

use crate::Editor;
use crate::model::blame::full_day;
use crate::ui::blame::{CommitPopup, copy_revision, show_diff, show_in_log};
use crate::ui::popup::card;
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::{tr, trf};
use flux_base::motion;
use flux_base::popup::{POPUP_GAP, WINDOW_MARGIN};
use flux_base::theme::{self, Theme, UiColors};
use flux_git::BlameCommit;
use flux_platform::time::local_utc_offset;

const POPUP_WIDTH: f32 = 440.;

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
pub(in crate::ui::blame) fn place(editor: &Editor, popup: &CommitPopup) -> Option<Point<Pixels>> {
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
    let message = annotations
        .messages
        .get(&popup.commit)
        .unwrap_or(&commit.summary)
        .clone();
    let body = div()
        .id("blame-message")
        .max_h(px(220.))
        .overflow_y_scroll()
        .text_size(px(13.))
        .line_height(px(19.))
        .text_color(ui.foreground)
        .whitespace_normal()
        .child(message);
    let content = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .opacity(fade.unwrap_or(1.))
        .child(who(
            commit,
            (commit.path != annotations.relative).then_some(&*commit.path),
            ui,
        ))
        .child(body)
        .child(links(popup.commit, ui, cx));
    let panel = card(ui)
        .id("blame-popup")
        .w(px(POPUP_WIDTH))
        .p(px(12.))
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

/// Who made the commit and when, its hash; `path` — the file had another name in it.
fn who(commit: &BlameCommit, path: Option<&str>, ui: UiColors) -> Div {
    let short: String = commit.oid.chars().take(8).collect();
    let time = commit.author_time;
    let when = full_day(time + i64::from(local_utc_offset(time)));
    let note = |text: String| {
        div()
            .truncate()
            .text_size(px(12.))
            .text_color(ui.text_muted)
            .child(text)
    };
    let head = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .child(commit.author.clone()),
        )
        .child(
            div()
                .flex_none()
                .font_family(theme::code_font())
                .text_size(px(12.))
                .text_color(ui.accent_text)
                .child(short),
        );
    let address = match commit.author_email.is_empty() {
        true => when,
        false => format!("{when} · {}", commit.author_email),
    };
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(head)
        .child(note(address))
        .children(path.map(|path| note(trf("In {0}", &[&path]))))
}

/// The commit in the log, its diff, its hash.
fn links(commit: usize, ui: UiColors, cx: &mut Context<Editor>) -> Div {
    let link = |id: &'static str, label: &'static str| {
        div()
            .id(id)
            .cursor_pointer()
            .text_color(ui.accent_text)
            .hover(|style| style.underline())
            .child(label)
    };
    div()
        .pt(px(8.))
        .border_t_1()
        .border_color(ui.divider)
        .flex()
        .gap(px(14.))
        .text_size(px(12.))
        .child(
            link("blame-show-in-log", tr("Show in Git Log")).on_click(cx.listener(
                move |editor, _: &ClickEvent, window, cx| show_in_log(editor, commit, window, cx),
            )),
        )
        .child(
            link("blame-show-diff", tr("Show Diff")).on_click(cx.listener(
                move |editor, _: &ClickEvent, window, cx| {
                    if let Some(annotations) = editor.blame.annotations.as_mut() {
                        annotations.popup = None;
                    }
                    show_diff(editor, commit, window, cx)
                },
            )),
        )
        .child(link("blame-copy", tr("Copy Revision Number")).on_click(
            cx.listener(move |editor, _: &ClickEvent, _, cx| copy_revision(editor, commit, cx)),
        ))
}
