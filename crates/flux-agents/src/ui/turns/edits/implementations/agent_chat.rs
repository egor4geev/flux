use std::path::{Path, PathBuf};
use std::sync::Arc;

use flux_agent::{EntryId, EntryKind, FileRestore, UserInput};
use gpui::{AppContext, ClipboardItem, Context, Image, Window};

use crate::chat::{AgentChat, AgentChatEvent};
use crate::ui::turns::edits::{
    changed_since, current, file_name, find_tool, guard_root, relative, restore_files, to_restore,
};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::IconName;
use flux_base::notifications::Notification;
use flux_editor::diff_view::DiffSide;

/// The question lists this many files; the rest are "and N more".
const LISTED_FILES: usize = 12;

impl AgentChat {
    /// A message of the user (or a subagent reply) to the clipboard: its displayed text.
    pub fn copy_message(&mut self, id: EntryId, cx: &mut Context<Self>) {
        let text = self
            .session()
            .read(cx)
            .model()
            .entries
            .iter()
            .find_map(|entry| match &entry.kind {
                EntryKind::User(user) if entry.id == id => Some(
                    crate::model::transcript::classify_user_message(user)
                        .1
                        .into_owned(),
                ),
                _ => None,
            });
        if let Some(text) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// The message back in the field, to change and send again: the conversation continues from
    /// just before it (what came after it stays in the session's record, not in the chat). Where
    /// it goes back to comes from the CLI's record of the session; a message that isn't there
    /// can't be edited — a question says why.
    pub fn edit_message(&mut self, id: EntryId, window: &mut Window, cx: &mut Context<Self>) {
        let Some((text, images)) = self.user_message(id, cx) else {
            return;
        };
        let point = self
            .session()
            .update(cx, |session, cx| session.edit_point(id, cx));
        cx.spawn_in(window, async move |chat, cx| match point.await {
            Ok(point) => {
                chat.update_in(cx, |chat, window, cx| {
                    let images = images
                        .into_iter()
                        .map(|(format, bytes)| Arc::new(Image::from_bytes(format, bytes)))
                        .collect();
                    chat.composer().update(cx, |composer, cx| {
                        composer.start_edit(point, &text, images, window, cx)
                    });
                })
                .ok();
            }
            Err(reason) => {
                Dialog::warning(tr("This message can't be edited"))
                    .message(reason)
                    .primary(tr("OK"))
                    .show_async(cx)
                    .await;
            }
        })
        .detach();
    }

    /// The last message goes again as it was: the agent failed on it.
    pub(crate) fn retry_last_message(&mut self, cx: &mut Context<Self>) {
        let last = self.session().read(cx).model().entries.iter().rev();
        let input = last
            .filter_map(|entry| match &entry.kind {
                EntryKind::User(user) if user.sender.is_none() && !user.cancelled => Some(user),
                _ => None,
            })
            .map(|user| UserInput {
                text: user.text.clone(),
                images: user.images.clone(),
                priority: None,
            })
            .next();
        if let Some(input) = input {
            self.session()
                .clone()
                .update(cx, |session, cx| session.send(input, cx));
        }
    }

    /// The files Claude changed after this message, back to what they were just before it (asks
    /// first; Claude's edits only — not what its commands did).
    pub fn rewind_code(&mut self, id: EntryId, window: &mut Window, cx: &mut Context<Self>) {
        let files = self.session().read(cx).model().restores_after(id);
        self.restore(
            files,
            tr("Rewind the code to before this message?"),
            window,
            cx,
        );
    }

    /// The "Done" card's Review: the window with the turn's files, the one in `path` in sight.
    pub fn review_turn(
        &mut self,
        turn_end: EntryId,
        path: Option<PathBuf>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.emit(AgentChatEvent::ReviewTurn {
            turn: turn_end,
            path,
        });
    }

    /// A file of the turn against its text before the turn, in a diff tab.
    pub(crate) fn compare_turn_file(
        &mut self,
        turn_end: EntryId,
        path: &Path,
        cx: &mut Context<Self>,
    ) {
        let files = self.session().read(cx).model().turn_restores(turn_end);
        if let Some(file) = files.into_iter().find(|file| file.path == path) {
            cx.emit(AgentChatEvent::OpenCompare {
                path: file.path,
                left: DiffSide::Text {
                    label: tr("Before this turn").to_string(),
                    text: file.before.map(Arc::from),
                },
                right: DiffSide::WorkingCopy,
            });
        }
    }

    /// The "Done" card's Rollback: the turn's changes undone — every file, or the one in `path`.
    pub fn rollback_turn(
        &mut self,
        turn_end: EntryId,
        path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let files: Vec<FileRestore> = self
            .session()
            .read(cx)
            .model()
            .turn_restores(turn_end)
            .into_iter()
            .filter(|file| path.as_ref().is_none_or(|path| *path == file.path))
            .collect();
        let question = match files.as_slice() {
            [file] => trf(
                "Roll back Claude's changes to {0}?",
                &[&file_name(&file.path)],
            ),
            _ => tr("Roll back the changes of this turn?").to_string(),
        };
        self.restore(files, question, window, cx);
    }

    /// An edit card's Diff: the file before and after this edit of Claude (the Edit / Write call
    /// `tool`), read-only.
    pub fn diff_edit(&mut self, tool: EntryId, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.session().read(cx).model().edit_restore(tool) else {
            return;
        };
        let right = match file.after {
            Some(after) => DiffSide::Text {
                label: tr("After the edit").to_string(),
                text: Some(Arc::from(after)),
            },
            // The result can't be worked out (a notebook): the file as it is now.
            None => DiffSide::WorkingCopy,
        };
        cx.emit(AgentChatEvent::OpenCompare {
            path: file.path,
            left: DiffSide::Text {
                label: tr("Before the edit").to_string(),
                text: file.before.map(Arc::from),
            },
            right,
        });
    }

    /// An edit card's Rollback: this edit undone. A file that changed after it gets the edit's own
    /// text replaced back, when that text is still there once; otherwise a question offers the
    /// diff.
    pub fn rollback_edit(&mut self, tool: EntryId, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.session().read(cx).model();
        let Some(file) = model.edit_restore(tool) else {
            return;
        };
        let call = model
            .entries
            .iter()
            .find_map(|entry| find_tool(entry, tool));
        let guard = guard_root(&model.info);
        let Ok(disk) = current(guard.as_deref(), &file.path) else {
            cx.emit(AgentChatEvent::Notify(Notification::error(tr(
                "Couldn't roll back Claude's changes",
            ))));
            return;
        };
        if disk == file.before {
            cx.emit(AgentChatEvent::Notify(Notification::info(tr(
                "The files are as they were before Claude's edits",
            ))));
            return;
        }
        let restored = if (disk.is_some() || guard.is_some()) && disk == file.after {
            Some(file.before.clone())
        } else {
            match (&disk, &call) {
                (Some(text), Some((name, input))) => {
                    flux_agent::edits::reverted_text(name, input, text)
                        .ok()
                        .map(Some)
                }
                _ => None,
            }
        };
        let name = file_name(&file.path);
        match restored {
            Some(text) => {
                let question = trf("Roll back this edit of {0}?", &[&name]);
                let file = FileRestore {
                    before: text,
                    // Checked above: what's on disk is what the edit left, or the edit is undone
                    // where it is.
                    after: disk,
                    ..file
                };
                self.restore(vec![file], question, window, cx);
            }
            None => {
                let answer = Dialog::warning(trf("Can't roll back this edit of {0}", &[&name]))
                    .message(tr(
                        "The file changed after the edit, and the edited text isn't in it as it was. Compare the edit with the file and undo it by hand.",
                    ))
                    .primary(tr("Show Diff"))
                    .cancel(tr("Cancel"))
                    .show(window, cx);
                cx.spawn_in(window, async move |chat, cx| {
                    if answer.await == Some(0) {
                        chat.update_in(cx, |chat, window, cx| chat.diff_edit(tool, window, cx))
                            .ok();
                    }
                })
                .detach();
            }
        }
    }

    /// Stops a running `!` command (the entry `id`).
    pub fn stop_shell(&mut self, id: EntryId, cx: &mut Context<Self>) {
        self.session()
            .update(cx, |session, cx| session.stop_shell(id, cx));
    }

    /// A subagent's conversation (the Agent call `tool`) on the chat's place, live; Esc — back.
    pub fn open_agent(&mut self, tool: EntryId, window: &mut Window, cx: &mut Context<Self>) {
        self.show_agent(tool, window, cx);
    }

    /// The pictures of the user's message `id` in the picture popup, the `index`th in sight.
    pub fn preview_images(&mut self, id: EntryId, index: usize, cx: &mut Context<Self>) {
        let pictures: Vec<_> = {
            let session = self.session().read(cx);
            let Some(user) = crate::transcript::find_user(&session.model().entries, id) else {
                return;
            };
            user.images
                .iter()
                .enumerate()
                .map(|(index, image)| {
                    flux_media_ui::image_popup::conversation_picture(
                        index,
                        &image.media_type,
                        Arc::from(&*image.data.load()),
                    )
                })
                .collect()
        };
        cx.emit(AgentChatEvent::PreviewImages { pictures, index });
    }

    /// Opens the `index`th image returned by tool entry `id` directly in an `ImageView` tab.
    ///
    /// Uses the on-disk `saved_path` when it exists (so Reveal in Finder / Open work seamlessly)
    /// and falls back to the in-memory `ToolResult.images` bytes otherwise.
    pub fn open_tool_image(&mut self, id: EntryId, index: usize, cx: &mut Context<Self>) {
        let source = {
            let session = self.session().read(cx);
            let Some(tool) = crate::transcript::find_tool(&session.model().entries, id) else {
                return;
            };
            let saved_path = match &tool.call {
                flux_agent::ToolCall::ImageGeneration { saved_path, .. } => saved_path.as_deref(),
                _ => None,
            };
            if index == 0
                && let Some(path) = saved_path.filter(|p| p.is_file())
            {
                flux_media_ui::image_view::ImageSource::File(path.to_path_buf())
            } else {
                let Some(image) = tool
                    .result
                    .as_ref()
                    .and_then(|result| result.images.get(index))
                else {
                    return;
                };
                let name = crate::transcript::tool_image_filename(tool, index, &image.media_type);
                flux_media_ui::image_view::ImageSource::Bytes {
                    name,
                    media_type: image.media_type.clone(),
                    data: Arc::from(&*image.data.load()),
                }
            }
        };
        cx.emit(AgentChatEvent::OpenImage(source));
    }

    /// Saves the `index`th image returned by tool entry `id` to a user-chosen path.
    pub fn save_tool_image(
        &mut self,
        id: EntryId,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tool) = crate::transcript::find_tool(&self.session().read(cx).model().entries, id)
        else {
            return;
        };
        let source = if let Some(image) = tool
            .result
            .as_ref()
            .and_then(|result| result.images.get(index))
            .filter(|img| !img.data.is_empty())
        {
            flux_media_ui::image_view::ImageSource::Bytes {
                name: crate::transcript::tool_image_filename(tool, index, &image.media_type),
                media_type: image.media_type.clone(),
                data: Arc::from(&*image.data.load()),
            }
        } else if index == 0
            && let flux_agent::ToolCall::ImageGeneration {
                saved_path: Some(path),
                ..
            } = &tool.call
        {
            flux_media_ui::image_view::ImageSource::File(path.clone())
        } else {
            return;
        };
        source.save_as(window, cx);
    }

    /// The user's message `id`: its text and pictures.
    #[allow(clippy::type_complexity)]
    fn user_message(
        &self,
        id: EntryId,
        cx: &Context<Self>,
    ) -> Option<(String, Vec<(gpui::ImageFormat, Vec<u8>)>)> {
        self.session()
            .read(cx)
            .model()
            .entries
            .iter()
            .find_map(|entry| match &entry.kind {
                EntryKind::User(user) if entry.id == id => Some((
                    user.text.clone(),
                    user.images
                        .iter()
                        .map(|image| {
                            (
                                crate::transcript::image_format(&image.media_type),
                                image.data.to_vec(),
                            )
                        })
                        .collect(),
                )),
                _ => None,
            })
    }

    /// Puts files back after a question (`question` — its title) that lists them and warns about
    /// the ones changed since Claude's last edit; files Claude created go to the Trash. Open
    /// documents follow, a notification says how it went.
    fn restore(
        &mut self,
        files: Vec<FileRestore>,
        question: impl Into<gpui::SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let guard = guard_root(&self.session().read(cx).model().info);
        let files = to_restore(files, guard.as_deref());
        if files.is_empty() {
            cx.emit(AgentChatEvent::Notify(Notification::info(tr(
                "The files are as they were before Claude's edits",
            ))));
            return;
        }
        let root = self.session().read(cx).model().info.cwd.clone();
        let mut list = String::new();
        for file in files.iter().take(LISTED_FILES) {
            list.push_str(&relative(&file.path, &root));
            if file.before.is_none() {
                list.push_str(&format!(" — {}", tr("to the Trash")));
            }
            list.push('\n');
        }
        if files.len() > LISTED_FILES {
            list.push_str(&trf("and {0} more", &[&(files.len() - LISTED_FILES)]));
        }
        let mut dialog = Dialog::warning(question)
            .message(tr(
                "The files go back as they were before Claude's edits. What Claude's commands changed stays.",
            ))
            .details(list.trim_end().to_string());
        for file in &files {
            if changed_since(file, guard.as_deref()) {
                if guard.is_some() {
                    cx.emit(AgentChatEvent::Notify(
                        Notification::error(tr("Couldn't roll back Claude's changes"))
                            .body(file.path.display().to_string()),
                    ));
                    return;
                }
                dialog = dialog.point(
                    IconName::Warning,
                    trf(
                        "{0} changed after Claude's edit: those changes go too",
                        &[&file_name(&file.path)],
                    ),
                    true,
                );
            }
        }
        let answer = dialog
            .danger(tr("Rollback"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn_in(window, async move |chat, cx| {
            if answer.await != Some(0) {
                return;
            }
            let paths: Vec<PathBuf> = files.iter().map(|file| file.path.clone()).collect();
            let errors = cx
                .background_spawn(async move { restore_files(&files, guard.as_deref()) })
                .await;
            chat.update(cx, |chat, cx| {
                let notification = if errors.is_empty() {
                    flux_base::telemetry::record(flux_base::telemetry::Metric::EditRollback);
                    Notification::success(match paths.as_slice() {
                        [path] => trf("Rolled back Claude's changes: {0}", &[&file_name(path)]),
                        _ => trf(
                            "Rolled back Claude's changes in {0}",
                            &[&trn(paths.len(), "{n} file", "{n} files")],
                        ),
                    })
                } else {
                    Notification::error(tr("Couldn't roll back Claude's changes"))
                        .body(errors.join("\n"))
                };
                if errors.is_empty() {
                    chat.session()
                        .update(cx, |session, cx| session.files_restored(paths, cx));
                }
                cx.emit(AgentChatEvent::Notify(notification));
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(feature = "scenario")]
pub(crate) fn scenario_actions(element: gpui::Div, cx: &mut Context<AgentChat>) -> gpui::Div {
    use crate::ui::turns::scenario::*;
    use gpui::InteractiveElement;
    let user = |kind: &EntryKind| matches!(kind, EntryKind::User(_));
    let turn = |kind: &EntryKind| matches!(kind, EntryKind::TurnEnd(_));
    let edit = |kind: &EntryKind| matches!(kind, EntryKind::Tool(tool) if flux_agent::edits::is_edit_tool(&tool.name));
    element
        .on_action(cx.listener(move |chat, _: &EditLastMessage, window, cx| {
            if let Some(id) = chat.last_entry(user, cx) {
                chat.edit_message(id, window, cx)
            }
        }))
        .on_action(cx.listener(move |chat, _: &RewindLastMessage, window, cx| {
            if let Some(id) = chat.last_entry(user, cx) {
                chat.rewind_code(id, window, cx)
            }
        }))
        .on_action(cx.listener(move |chat, _: &ReviewLastTurn, window, cx| {
            if let Some(id) = chat.last_entry(turn, cx) {
                chat.review_turn(id, None, window, cx)
            }
        }))
        .on_action(cx.listener(move |chat, _: &RollbackLastTurn, window, cx| {
            if let Some(id) = chat.last_entry(turn, cx) {
                chat.rollback_turn(id, None, window, cx)
            }
        }))
        .on_action(cx.listener(move |chat, _: &DiffLastEdit, window, cx| {
            if let Some(id) = chat.last_entry(edit, cx) {
                chat.diff_edit(id, window, cx)
            }
        }))
        .on_action(cx.listener(move |chat, _: &RollbackLastEdit, window, cx| {
            if let Some(id) = chat.last_entry(edit, cx) {
                chat.rollback_edit(id, window, cx)
            }
        }))
}

#[cfg(not(feature = "scenario"))]
pub(crate) fn scenario_actions(element: gpui::Div, _cx: &mut Context<AgentChat>) -> gpui::Div {
    element
}

#[cfg(feature = "scenario")]
impl AgentChat {
    /// The last entry of the conversation that `pick` takes.
    fn last_entry(&self, pick: impl Fn(&EntryKind) -> bool, cx: &Context<Self>) -> Option<EntryId> {
        let model = self.session().read(cx).model();
        model
            .entries
            .iter()
            .rev()
            .find(|entry| pick(&entry.kind))
            .map(|entry| entry.id)
    }
}
