use crate::base::{
    notifications::Notification,
    theme::{Appearance, Theme},
};
use crate::i18n::tr;
use crate::workspace::{
    Workspace,
    board_host::{native_surface_scale, page_colors, page_palette},
    library::{Library, StandalonePage},
};
use flux_board::{BoardPermissionScope, StoredBoard};
use flux_web::{Command, NativePage, PageNotice};
use gpui::{Context, Window};
use std::time::Duration;

impl Workspace {
    /// Each navigation invalidates the previous load, native events and ready timeout.
    /// Delays `NativePage::open` until final stage bounds are measured so the web view never lays
    /// out at 1×1 before resizing to full screen.
    pub(in crate::workspace::library) fn mount_standalone(
        &mut self,
        id: &str,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.library.page = None;
        self.library.pending_board = None;
        self.library.bounds = None;
        self.library.epoch += 1;
        let epoch = self.library.epoch;
        let read = Library::read(id.into(), cx);
        cx.spawn_in(win, async move |weak, cx| {
            let board = read.await;
            let _ = weak.update_in(cx, |ws, win, cx| {
                if ws.library.epoch != epoch {
                    return;
                }
                let Ok(Ok(stored)) = board else {
                    ws.standalone_failed(cx);
                    return;
                };
                if ws.library.bounds.is_some() {
                    ws.open_standalone_page(epoch, stored, win, cx);
                } else {
                    ws.library.pending_board = Some((epoch, stored));
                }
            });
        })
        .detach();
        cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(12))
                .await;
            weak.update(cx, |ws, cx| {
                if ws.library.epoch == epoch
                    && (ws.library.pending_board.is_some()
                        || ws
                            .library
                            .page
                            .as_ref()
                            .is_some_and(|p| !p.ready && !p.access.is_busy()))
                {
                    ws.standalone_failed(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    pub(in crate::workspace::library) fn try_open_pending_standalone(
        &mut self,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.library.bounds.is_none() || self.library.page.is_some() {
            return;
        }
        let Some((epoch, stored)) = self.library.pending_board.take() else {
            return;
        };
        if epoch == self.library.epoch {
            self.open_standalone_page(epoch, stored, win, cx);
        }
    }

    fn open_standalone_page(
        &mut self,
        epoch: u64,
        stored: StoredBoard,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok((page, rx)) = NativePage::open(win, &stored.document) else {
            self.standalone_failed(cx);
            return;
        };
        let palette = page_palette(cx);
        let dark = Theme::get(cx).appearance == Appearance::Dark;
        let _ = page.send(Command::Theme {
            dark,
            colors: &page_colors(palette),
        });
        let board_id = stored.summary.id.clone();
        let scope = BoardPermissionScope::Saved {
            saved_board_id: board_id.clone(),
        };
        let access =
            crate::workspace::library::PageAccess::for_board(Some(scope), stored.document.html());
        self.library.page = Some(StandalonePage {
            access,
            page,
            ready: false,
            palette,
            dark,
            snapshot_pending: false,
            capture_again: false,
            capture_timer: None,
        });
        self.sync_network_views(cx);
        self.sync_standalone(win, cx);
        cx.notify();
        cx.spawn_in(win, async move |weak, cx| {
            while let Ok(event) = rx.recv().await {
                let active = weak.update_in(cx, |ws, win, cx| {
                    if ws.library.epoch != epoch {
                        return false;
                    }
                    match event {
                        PageNotice::Fetch { id, url } => ws.request_network(id, url, cx),
                        PageNotice::FetchBlocked(reason) => ws.record_network_blocked(&reason, cx),
                        PageNotice::Ready => {
                            if let Some(page) = ws.library.page.as_mut() {
                                page.ready = true;
                            }
                            ws.sync_standalone(win, cx);
                            ws.schedule_standalone_capture(cx);
                        }
                        PageNotice::Snapshot(bytes) => {
                            let retry = if let Some(page) = ws.library.page.as_mut() {
                                page.snapshot_pending = false;
                                std::mem::take(&mut page.capture_again)
                            } else {
                                false
                            };
                            if let Some(view) = ws.library.standalone.clone() {
                                view.update(cx, |v, cx| v.set_live_snapshot(bytes, cx));
                            }
                            if retry {
                                ws.schedule_standalone_capture(cx);
                            }
                        }
                        PageNotice::SnapshotFailed => {
                            let retry = if let Some(page) = ws.library.page.as_mut() {
                                page.snapshot_pending = false;
                                std::mem::take(&mut page.capture_again)
                            } else {
                                false
                            };
                            if retry {
                                ws.schedule_standalone_capture(cx);
                            }
                        }
                        PageNotice::Terminated => {
                            ws.standalone_failed(cx);
                            return false;
                        }
                        // Only the native wrapper can change the page lifecycle.
                        PageNotice::Diagnostic(_)
                        | PageNotice::Inspection { .. }
                        | PageNotice::Resource { .. }
                        | PageNotice::Error(_) => {}
                    }
                    true
                });
                if !matches!(active, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn standalone_failed(&mut self, cx: &mut Context<Self>) {
        self.library.page = None;
        self.library.pending_board = None;
        self.library.epoch += 1;
        if let Some(view) = &self.library.standalone {
            view.update(cx, |v, cx| v.set_page_ready(false, cx));
        }
        self.notify(Notification::error(tr("Couldn’t open the board")), cx);
    }

    pub(in crate::workspace) fn schedule_standalone_capture(&mut self, cx: &mut Context<Self>) {
        let epoch = self.library.epoch;
        let Some(live) = self.library.page.as_mut() else {
            return;
        };
        live.capture_timer = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(350))
                .await;
            weak.update(cx, |ws, _| {
                if ws.library.epoch == epoch {
                    ws.capture_standalone();
                }
            })
            .ok();
        }));
    }

    fn capture_standalone(&mut self) {
        let Some(live) = self.library.page.as_mut() else {
            return;
        };
        if !live.ready {
            live.capture_again = true;
            return;
        }
        if live.snapshot_pending {
            live.capture_again = true;
            return;
        }
        live.snapshot_pending = true;
        live.page.snapshot();
    }

    pub(in crate::workspace) fn standalone_overlay(&self, rects: &[[f32; 4]]) {
        if let Some(live) = &self.library.page {
            live.page.set_overlays(rects);
        }
    }

    pub(in crate::workspace) fn sync_standalone(
        &mut self,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = &self.library.standalone else {
            return;
        };
        let covered = self.over_board(win, cx);
        let opening = view.read(cx).is_opening();
        let Some(live) = &mut self.library.page else {
            return;
        };
        // The Ask Agent menu changes hit testing, not the page viewport. WebKit stays
        // painted under GPUI. Replacing it with the original chat thumbnail here would
        // rescale a different viewport and discard the current scroll position on screen.
        let bounds = self.library.bounds.filter(|_| !covered);
        if let Some(rect) = bounds {
            let dark = Theme::get(cx).appearance == Appearance::Dark;
            let palette = page_palette(cx);
            if dark != live.dark || palette != live.palette {
                live.dark = dark;
                live.palette = palette;
                let _ = live.page.send(Command::Theme {
                    dark,
                    colors: &page_colors(palette),
                });
            }
            let scale = native_surface_scale(cfg!(windows), win.ui_scale(), win.scale_factor());
            live.page.position(
                [rect.x, rect.y, rect.width, rect.height],
                scale,
                if rect.phone_frame { 26. } else { 0. },
                live.ready && rect.visible && !opening,
            );
        } else {
            live.page.hide();
        }
        let visible = bounds.is_some() && live.ready && !opening && !cfg!(feature = "scenario");
        if view.read(cx).page_ready() != visible {
            view.update(cx, |v, cx| v.set_page_ready(visible, cx));
        }
    }
}
