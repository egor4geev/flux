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
use flux_web::{Command, NativePage, PageNotice};
use gpui::{Context, Window};
use std::time::Duration;

impl Workspace {
    /// Each navigation invalidates the previous load, native events and ready timeout.
    pub(in crate::workspace::library) fn mount_standalone(
        &mut self,
        id: &str,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.library.page = None;
        self.library.bounds = None;
        self.library.epoch += 1;
        let epoch = self.library.epoch;
        let read = Library::read(id.into(), cx);
        cx.spawn_in(win, async move |weak, cx| {
            let board = read.await;
            let Ok(Some(rx)) = weak.update_in(cx, |ws, win, cx| {
                if ws.library.epoch != epoch {
                    return None;
                }
                let opened = board
                    .ok()?
                    .ok()
                    .and_then(|b| NativePage::open(win, &b.document).ok());
                let Some((page, rx)) = opened else {
                    ws.standalone_failed(cx);
                    return None;
                };
                let palette = page_palette(cx);
                let dark = Theme::get(cx).appearance == Appearance::Dark;
                let _ = page.send(Command::Theme {
                    dark,
                    colors: &page_colors(palette),
                });
                ws.library.page = Some(StandalonePage {
                    access: Default::default(),
                    page,
                    ready: false,
                    palette,
                    dark,
                });
                ws.sync_standalone(win, cx);
                cx.notify();
                Some(rx)
            }) else {
                return;
            };
            while let Ok(event) = rx.recv().await {
                let active = weak.update_in(cx, |ws, win, cx| {
                    if ws.library.epoch != epoch {
                        return false;
                    }
                    match event {
                        PageNotice::Fetch { id, url } => ws.request_network(id, url, cx),
                        PageNotice::Ready => {
                            if let Some(page) = ws.library.page.as_mut() {
                                page.ready = true;
                            }
                            ws.sync_standalone(win, cx);
                        }
                        PageNotice::Terminated => {
                            ws.standalone_failed(cx);
                            return false;
                        }
                        // Only the native wrapper can change the page lifecycle.
                        PageNotice::Diagnostic(_)
                        | PageNotice::Inspection { .. }
                        | PageNotice::Resource { .. }
                        | PageNotice::Error(_)
                        | PageNotice::Snapshot(_)
                        | PageNotice::SnapshotFailed => {}
                    }
                    true
                });
                if !matches!(active, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(12))
                .await;
            weak.update(cx, |ws, cx| {
                if ws.library.epoch == epoch && ws.library.page.as_ref().is_some_and(|p| !p.ready) {
                    ws.standalone_failed(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn standalone_failed(&mut self, cx: &mut Context<Self>) {
        self.library.page = None;
        self.library.epoch += 1;
        if let Some(view) = &self.library.standalone {
            view.update(cx, |v, cx| v.set_page_ready(false, cx));
        }
        self.notify(Notification::error(tr("Couldn’t open the board")), cx);
    }

    pub(in crate::workspace) fn standalone_overlay(&self, rect: [f32; 4]) {
        if let Some(live) = &self.library.page {
            live.page.set_overlay(rect);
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
        let covered = self.over_board(cx);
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
                live.ready && rect.visible,
            );
        } else {
            live.page.hide();
        }
        let visible = bounds.is_some() && live.ready && !cfg!(feature = "scenario");
        if view.read(cx).page_ready() != visible {
            view.update(cx, |v, cx| v.set_page_ready(visible, cx));
        }
    }
}
