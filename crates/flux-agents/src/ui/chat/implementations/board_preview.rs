//! An explicit user gesture is required before a loopback address can enter the deck.
use crate::ui::chat::AgentChat;
use flux_board::{BoardCommand, PREVIEW_ID};
use gpui::{Context, Window};

impl AgentChat {
    pub(super) fn handle_preview_command(
        &mut self,
        cmd: &BoardCommand,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match cmd {
            BoardCommand::BeginPreview | BoardCommand::ReloadPreview => {
                let current = self
                    .visible_board(cx)
                    .and_then(|b| b.document().preview())
                    .cloned();
                self.board.finish_save(None, win, cx);
                self.cancel_board_annotation(cx);
                self.request_current_snapshot(win, cx);
                self.board.edit_preview(current.as_ref(), win, cx);
                if matches!(cmd, BoardCommand::ReloadPreview) && current.is_some() {
                    self.open_local_preview(true, win, cx);
                }
            }
            BoardCommand::ConfirmPreview => self.open_local_preview(false, win, cx),
            BoardCommand::CancelPreview => {
                self.board.close_preview_form();
                self.focus_composer(win, cx);
            }
            _ => {
                if self.board.preview_input().is_some() {
                    self.board.close_preview_form();
                    self.focus_composer(win, cx);
                }
                return false;
            }
        }
        true
    }

    fn open_local_preview(&mut self, reload: bool, win: &mut Window, cx: &mut Context<Self>) {
        let Some((token, target)) = self.board.preview_request(cx) else {
            return;
        };
        let title = target
            .address()
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .trim_start_matches("http://")
            .chars()
            .take(100)
            .collect::<String>();
        let requested = target.clone();
        let load = cx
            .background_executor()
            .spawn(async move { target.load_document() });
        cx.spawn_in(win, async move |weak, cx| {
            let result = load.await;
            let _ = weak.update_in(cx, |chat, win, cx| {
                if !chat.board.preview_still_requested(token, &requested, cx) {
                    cx.notify();
                    return;
                }
                let wide = chat.board_is_wide();
                let result = result.and_then(|doc| {
                    chat.session.update(cx, |session, cx| {
                        session.show_board(PREVIEW_ID.into(), title, doc, true, wide, cx)?;
                        session.select_board(PREVIEW_ID, cx);
                        session.open_board(wide, cx);
                        Ok(())
                    })
                });
                if result.is_err() {
                    chat.board.preview_failed();
                } else {
                    if !reload {
                        flux_base::telemetry::record(
                            flux_base::telemetry::Metric::BoardLivePreview,
                        );
                    }
                    chat.board.close_preview_form();
                    chat.focus_composer(win, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }
}
