//! Window-level editor bindings: Go to Line, Git blame actions, open-file links, and the
//! background syntax-tree sweep's editor provider.

use flux_git_store::actions as git;
use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, Window};

use super::Workspace;
use crate::editor::popup::{FIELD_TEXT_INSET, FORM_HEIGHT};
use crate::editor::{Editor, blame, go_to_line, highlighter};
use crate::i18n::tr;

/// Registers the callback that lists every open editor across all windows for the highlighter's
/// background parse-tree sweep.
pub(super) fn install_highlighter_provider(cx: &mut App) {
    highlighter::set_editors_provider(all_editors, cx);
}

fn all_editors(cx: &App) -> Vec<Entity<Editor>> {
    let mut editors = Vec::new();
    for handle in cx.windows() {
        let Some(window) = handle.downcast::<Workspace>() else {
            continue;
        };
        let Ok(workspace) = window.read(cx) else {
            continue;
        };
        editors.extend(workspace.editors(cx));
    }
    editors
}

/// Opens (or closes) the Go to Line form for the active editor.
pub(super) fn toggle_go_to_line(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(editor) = workspace.active_editor() else {
        return;
    };
    let anchor = Workspace::caret_anchor(workspace, window, cx);
    workspace.toggle_modal(window, cx, move |window, cx| {
        go_to_line::GoToLine::new(editor, window, cx)
    });
    workspace.anchor_modal_at_text(anchor, FIELD_TEXT_INSET, FORM_HEIGHT, window);
}

/// Window-level blame and history actions: `Annotate`, `ShowFileHistory`, `ShowSelectionHistory`.
pub(super) fn blame_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(
        |this, _: &git::Annotate, _, cx| match this.active_editor() {
            Some(editor) => editor.update(cx, blame::toggle),
            None => this.show_message(tr("Open a file to annotate it").into(), cx),
        },
    ))
    .on_action(cx.listener(
        |this, _: &git::ShowFileHistory, window, cx| match this.active_path(cx) {
            Some(path) => {
                window.dispatch_action(Box::new(git::ShowHistory { path, lines: None }), cx)
            }
            None => this.show_message(tr("Open a file to see its history").into(), cx),
        },
    ))
    .on_action(
        cx.listener(|this, _: &git::ShowSelectionHistory, window, cx| {
            let Some(editor) = this.active_editor() else {
                return this.show_message(tr("Open a file to see its history").into(), cx);
            };
            match blame::selection_history(&editor, cx) {
                Ok(action) => window.dispatch_action(Box::new(action), cx),
                Err(message) => this.show_message(message.into(), cx),
            }
        }),
    )
}
