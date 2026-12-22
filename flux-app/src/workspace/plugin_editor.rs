use std::sync::mpsc::Sender;

use flux_plugin::api::types::Range as ApiRange;
use flux_plugin::runtime::{EditorCall, EditorReply};
use gpui::{App, Context, Window};

use super::OpenReply;
use crate::i18n::{tr, trf};
use crate::plugins::{edit_ranges, editor_info, resolve, selections_of, to_offset};
use crate::workspace::Workspace;

/// A call of the `editors` interface: the reply goes back through `reply` (the plugin's thread
/// waits for it).
pub(super) fn editor_call(
    workspace: &mut Workspace,
    plugin: &str,
    call: &EditorCall,
    reply: &Sender<EditorReply>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let send = |answer: EditorReply| {
        reply.send(answer).ok();
    };
    let find = |id: u64, cx: &App| {
        workspace
            .editors(cx)
            .into_iter()
            .find(|editor| editor.entity_id().as_u64() == id)
    };
    let closed = || Err(tr("The document is closed").to_string());
    match call {
        EditorCall::Active => send(EditorReply::Editor(
            workspace
                .active_editor()
                .map(|editor| editor_info(&editor, cx)),
        )),
        EditorCall::List => send(EditorReply::Editors(
            workspace
                .editors(cx)
                .iter()
                .map(|editor| editor_info(editor, cx))
                .collect(),
        )),
        EditorCall::Text(id) => send(EditorReply::Text(
            find(*id, cx).map(|editor| editor.read(cx).document().text().to_string()),
        )),
        EditorCall::Selections(id) => send(EditorReply::Selections(
            find(*id, cx)
                .map(|editor| selections_of(editor.read(cx)))
                .unwrap_or_default(),
        )),
        EditorCall::SetSelections(id, ranges) => {
            let Some(editor) = find(*id, cx) else {
                return send(EditorReply::Done(closed()));
            };
            if ranges.is_empty() {
                return send(EditorReply::Done(Err(tr("No selections given").into())));
            }
            editor.update(cx, |editor, cx| {
                let text = editor.document().text().clone();
                let ranges = ranges
                    .iter()
                    .map(|range| to_offset(&text, &range.start)..to_offset(&text, &range.end))
                    .collect();
                editor.select_ranges(ranges, 0, cx);
            });
            send(EditorReply::Done(Ok(())))
        }
        EditorCall::Edit(id, edits) => {
            let Some(editor) = find(*id, cx) else {
                return send(EditorReply::Done(closed()));
            };
            let result = editor.update(cx, |editor, cx| {
                if editor.is_read_only() || editor.is_message() {
                    return Err(tr("The document is read-only").to_string());
                }
                let edits = edit_ranges(editor.document_mut().text(), edits)?;
                editor.replace_ranges(edits, cx);
                Ok(())
            });
            send(EditorReply::Done(result))
        }
        EditorCall::Save(id) => {
            let Some(editor) = find(*id, cx) else {
                return send(EditorReply::Done(closed()));
            };
            editor.update(cx, |editor, cx| editor.save(cx).detach());
            send(EditorReply::Done(Ok(())))
        }
        EditorCall::Open(path, selection) => {
            // A click on a row of the plugin's tool window opened it: the keyboard stays there.
            let focus = !workspace
                .plugins
                .read(cx)
                .tool_windows()
                .iter()
                .any(|tool| tool.plugin.as_ref() == plugin && tool.view.read(cx).opened_by_click());
            open_for_plugin(
                workspace,
                path,
                *selection,
                focus,
                reply.clone(),
                window,
                cx,
            )
        }
    }
}

/// `editors.open`: opens a file (relative paths are in the project) or goes to its tab, selects
/// the span in the middle of the view, and replies with the document's id. `focus` — the editor
/// takes the keyboard; without it, focus stays where it was (a tool window that opens a file on a
/// single click keeps it, as the file tree does).
pub(crate) fn open_for_plugin(
    workspace: &mut Workspace,
    path: &str,
    selection: Option<ApiRange>,
    focus: bool,
    reply: Sender<EditorReply>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let path = resolve(workspace.root(), path);
    let guard = OpenReply {
        reply: Some(reply),
        path: path.clone(),
    };
    workspace.open_and(path, focus, window, cx, move |this, cx| {
        let Some(editor) = this.active_editor() else {
            return;
        };
        if let Some(selection) = selection {
            editor.update(cx, |editor, cx| {
                let text = editor.document().text().clone();
                let start = to_offset(&text, &selection.start);
                let end = to_offset(&text, &selection.end);
                editor.select_range(start..end, cx);
            });
        }
        guard.send(EditorReply::Opened(Ok(editor.entity_id().as_u64())));
    });
}

impl OpenReply {
    fn send(mut self, answer: EditorReply) {
        if let Some(reply) = self.reply.take() {
            reply.send(answer).ok();
        }
    }
}

impl Drop for OpenReply {
    fn drop(&mut self) {
        if let Some(reply) = self.reply.take() {
            let error = trf("Couldn't open {0}", &[&self.path.display()]);
            reply.send(EditorReply::Opened(Err(error))).ok();
        }
    }
}
