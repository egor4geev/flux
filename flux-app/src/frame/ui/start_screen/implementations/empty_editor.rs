//! The editor area with no tab: a file to open, a new chat, the window's message.

use gpui::prelude::*;
use gpui::{Action, AnyElement, App, SharedString, Stateful, Window, div, px};

use crate::agents;
use crate::base::components::{self as ui, NoticeKind, RADIUS_MD};
use crate::base::icons::{IconName, icon};
use crate::base::landscape::{Surface, landscape};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::ui::start_screen::StartScreen;
use crate::i18n::tr;
use crate::search::file_finder;

pub(crate) fn render_empty_editor(
    screen: StartScreen,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ui = Theme::ui(cx);
    // Files from the command line are about to take the place: nothing flashes before them.
    if screen.loading {
        return div().size_full().into_any_element();
    }
    let open = match screen.new_file {
        Some(new_file) => div()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .child(
                div()
                    .mb_2()
                    .text_size(px(theme::TEXT_MD))
                    .text_color(ui.text_muted)
                    .child(tr("No files in the project yet")),
            )
            .child(
                row(
                    "empty-new-file",
                    IconName::FilePlus,
                    tr("New File…"),
                    None,
                    ui,
                )
                .on_click(move |_, window, cx| new_file(window, cx)),
            )
            .into_any_element(),
        None => action_row(
            "empty-open",
            IconName::Search,
            tr("Open File"),
            &file_finder::Toggle,
            ui,
            cx,
        )
        .into_any_element(),
    };
    let chat = action_row(
        "empty-chat",
        IconName::Sparkle,
        tr("New chat"),
        &agents::NewSession,
        ui,
        cx,
    );
    let notice = screen.notice.map(|notice| {
        let kind = if looks_like_error(notice) {
            NoticeKind::Error
        } else {
            NoticeKind::Info
        };
        div()
            .mt_4()
            .max_w(px(460.))
            .child(ui::notice(kind, notice.clone(), ui))
    });
    div()
        .relative()
        .size_full()
        .overflow_hidden()
        .children(landscape(Surface::EmptyEditor, window, cx))
        .child(
            div()
                .relative()
                .size_full()
                .px_4()
                .pb(gpui::relative(0.09))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .child(
                    icon(IconName::Logo, ui.accent)
                        .size(px(54.))
                        .opacity(0.6)
                        .mb_4(),
                )
                .child(open)
                .child(chat)
                .children(notice),
        )
        .into_any_element()
}

fn action_row(
    id: &'static str,
    glyph: IconName,
    label: &'static str,
    action: &dyn Action,
    ui: UiColors,
    cx: &App,
) -> Stateful<gpui::Div> {
    let keys = ui::shortcut_for(action, cx);
    let action = action.boxed_clone();
    row(id, glyph, label, keys, ui)
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// A row of the empty editor: its icon, what it does, its keys.
fn row(
    id: &'static str,
    glyph: IconName,
    label: &'static str,
    keys: Option<SharedString>,
    ui: UiColors,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(204.))
        .max_w_full()
        .h(px(34.))
        .px_3()
        .flex()
        .items_center()
        .gap_3()
        .rounded(px(RADIUS_MD))
        .text_size(px(theme::TEXT_MD))
        .text_color(ui.text_soft)
        .hover(|style| style.bg(ui.hover).text_color(ui.foreground))
        .active(|style| style.bg(ui.pressed))
        .child(icon(glyph, ui.text_soft).flex_none().size(px(16.)))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .children(keys.map(|keys| {
            div()
                .flex_none()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(keys)
        }))
}

/// Window messages have no severity levels, so an error is recognized by its wording (Cannot
/// open…).
fn looks_like_error(message: &str) -> bool {
    let message = message.to_lowercase();
    [
        "cannot",
        "error",
        "failed",
        "denied",
        "not found",
        "no such",
        // Russian messages (`i18n::tr`).
        "не удалось",
        "не найден",
        "ошибк",
    ]
    .iter()
    .any(|word| message.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_told_from_information() {
        assert!(looks_like_error("Cannot open a.rs: Permission denied"));
        assert!(looks_like_error("Save failed"));
        assert!(!looks_like_error("Project: ~/dev/flux"));
        assert!(!looks_like_error(
            "Deleted files with unsaved changes stay open — save to restore them"
        ));
    }
}
