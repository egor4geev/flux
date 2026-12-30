use std::collections::HashSet;
use std::path::PathBuf;

use flux_agent::EntryId;
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent,
    ScrollHandle, Window, px,
};

use crate::chat::{AgentChat, AgentChatEvent};
use crate::ui::turns::review::{ReviewFile, TurnReview};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::notifications::Notification;
use flux_base::theme::Theme;
use flux_editor::api::Location;

/// The window's size at most.
const WIDTH: f32 = 1120.;

const HEIGHT: f32 = 780.;

impl AgentChat {
    /// The window "Review" opens: the files of the turn ending at `turn`, `path` in sight.
    pub fn turn_review(
        chat: &Entity<Self>,
        turn: EntryId,
        path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<TurnReview>,
    ) -> TurnReview {
        // A rollback, here or in the chat, says when it is done.
        let rolled_back = cx.subscribe_in(chat, window, |review, _, event, _, cx| {
            if matches!(event, AgentChatEvent::Notify(_)) {
                review.reload(cx);
            }
        });
        flux_base::telemetry::record(flux_base::telemetry::Metric::FirstDiffReviewed);
        let session = chat.read(cx).session().read(cx);
        let mut review = TurnReview {
            chat: chat.downgrade(),
            turn,
            can_rollback: session.capabilities().file_rollback,
            root: session.model().info.cwd.clone(),
            title: session.title().to_string(),
            files: None,
            selected: path,
            side_by_side: false,
            accepted: HashSet::new(),
            recorded_accepts: HashSet::new(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            _subscriptions: vec![rolled_back],
        };
        review.reload(cx);
        review
    }
}

impl TurnReview {
    /// Compares the turn's files with the disk again, off the UI thread.
    fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.upgrade() else {
            return;
        };
        let model = chat.read(cx).session().read(cx).model();
        let guard = crate::turns::guard_root(&model.info);
        let restores = model.turn_restores(self.turn);
        cx.spawn(async move |review, cx| {
            let files = cx
                .background_spawn(async move {
                    let files = restores.into_iter().map(|file| {
                        // Only the recorded change can be rejected, never later edits.
                        let now = if guard.is_some() {
                            file.after
                        } else {
                            std::fs::read_to_string(&file.path).ok()
                        };
                        ReviewFile::new(file.path, file.before, now)
                    });
                    files.collect::<Vec<_>>()
                })
                .await;
            review
                .update(cx, |review, cx| {
                    review.files = Some(files);
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    /// The file in sight: the chosen one, else the first.
    pub(in crate::ui::turns::review) fn shown(&self) -> Option<&ReviewFile> {
        let files = self.files.as_ref()?;
        files
            .iter()
            .find(|file| Some(&file.path) == self.selected.as_ref())
            .or_else(|| files.first())
    }

    pub(in crate::ui::turns::review) fn select(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.selected = Some(path);
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        cx.notify();
    }

    fn select_by(&mut self, step: isize, cx: &mut Context<Self>) {
        let shown = self.shown().map(|file| file.path.clone());
        let Some(files) = self.files.as_ref().filter(|files| !files.is_empty()) else {
            return;
        };
        let at = files
            .iter()
            .position(|file| Some(&file.path) == shown.as_ref())
            .unwrap_or(0);
        let next = (at as isize + step).clamp(0, files.len() as isize - 1) as usize;
        let path = files[next].path.clone();
        self.select(path, cx);
    }

    /// The change stays: it folds away. The last one accepted closes nothing — the user may want
    /// to look again.
    pub(in crate::ui::turns::review) fn accept(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(key) = self.shown().and_then(|file| accept_key(file, index)) else {
            return;
        };
        if !self.accepted.remove(&key) {
            if self.recorded_accepts.insert(key.clone()) {
                flux_base::telemetry::record(flux_base::telemetry::Metric::EditAccept);
            }
            self.accepted.insert(key);
        }
        cx.notify();
    }

    pub(in crate::ui::turns::review) fn is_accepted(
        &self,
        file: &ReviewFile,
        index: usize,
    ) -> bool {
        accept_key(file, index).is_some_and(|key| self.accepted.contains(&key))
    }

    /// The change undone on disk, unless the file has changed since it was compared.
    pub(in crate::ui::turns::review) fn reject(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(file) = self.shown().cloned() else {
            return;
        };
        let Some(chat) = self.chat.upgrade() else {
            return;
        };
        let guard = crate::turns::guard_root(&chat.read(cx).session().read(cx).model().info);
        cx.spawn(async move |review, cx| {
            let (applied, errors) = cx
                .background_spawn(async move {
                    let before = file.without(index);
                    let restore = flux_agent::FileRestore {
                        path: file.path,
                        before,
                        after: file.now,
                    };
                    if guard.is_none()
                        && crate::turns::current(None, &restore.path) != Ok(restore.after.clone())
                    {
                        return (false, Vec::new());
                    }
                    (
                        true,
                        crate::turns::restore_files(&[restore], guard.as_deref()),
                    )
                })
                .await;
            review
                .update(cx, |review, cx| {
                    if !errors.is_empty() {
                        let failed = Notification::error(tr("Couldn't roll back Claude's changes"))
                            .body(errors.join("\n"));
                        review.tell(AgentChatEvent::Notify(failed), cx);
                    } else if applied {
                        flux_base::telemetry::record(flux_base::telemetry::Metric::EditRollback);
                    }
                    review.reload(cx);
                })
                .ok();
        })
        .detach();
    }

    /// The file or the whole turn back, after a question.
    pub(in crate::ui::turns::review) fn roll_back(
        &mut self,
        path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let turn = self.turn;
        self.chat
            .update(cx, |chat, cx| chat.rollback_turn(turn, path, window, cx))
            .ok();
    }

    /// The file in its own tab, on its first change; the window closes.
    pub(in crate::ui::turns::review) fn open_file(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.shown() else {
            return;
        };
        let first = file.hunks.first().map_or(0, |hunk| hunk.hunk.new.start);
        let location = Location {
            path: file.path.clone(),
            line: first as usize,
            start: 0,
            end: 0,
        };
        self.tell(AgentChatEvent::OpenLocation(location), cx);
        cx.emit(DismissEvent);
    }

    /// The file's comparison in a diff tab, where the right side can be edited.
    pub(in crate::ui::turns::review) fn open_diff(&mut self, cx: &mut Context<Self>) {
        let (turn, path) = (self.turn, self.shown().map(|file| file.path.clone()));
        if let Some(path) = path {
            self.chat
                .update(cx, |chat, cx| chat.compare_turn_file(turn, &path, cx))
                .ok();
            cx.emit(DismissEvent);
        }
    }

    fn tell(&self, event: AgentChatEvent, cx: &mut Context<Self>) {
        self.chat.update(cx, |_, cx| cx.emit(event)).ok();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => cx.emit(DismissEvent),
            "up" => self.select_by(-1, cx),
            "down" => self.select_by(1, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

fn accept_key(file: &ReviewFile, index: usize) -> Option<(PathBuf, u32, u32)> {
    let hunk = &file.hunks.get(index)?.hunk;
    Some((file.path.clone(), hunk.old.start, hunk.old.end))
}

impl EventEmitter<DismissEvent> for TurnReview {}

impl Focusable for TurnReview {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TurnReview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let room = window.viewport_size().width - px(48.);
        ui::window(ui)
            .w(px(WIDTH).min(room))
            .h(px(ui::dialog_height(HEIGHT, window)))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(self.render_bar(ui, cx))
            .child(self.render_body(ui, cx))
    }
}
