use std::sync::Arc;
use std::time::Duration;

use flux_board::gallery::{
    BoardGallery, DEMO_NOW_UNIX, FixtureSnapshotLoader, GalleryEvent, demo_boards, stress_boards,
};
use flux_board::standalone::{StandaloneBoard, StandaloneEvent};
use gpui::{AnyWindowHandle, App, AsyncApp, Focusable, Global, Window, prelude::*};

use crate::app::services::scenario::STEP_PAUSE;
use crate::app::services::scenario::structs::gallery_preview::GalleryPreview;

impl Global for GalleryPreview {}

/// Returns the active scenario gallery entity if opened by a `gallery:*` step.
pub(crate) fn active_gallery(cx: &App) -> Option<gpui::Entity<BoardGallery>> {
    cx.try_global::<GalleryPreview>()
        .map(|preview| preview.view.clone())
}

/// Returns the active standalone board entity if opened from the scenario gallery.
pub(crate) fn active_standalone(cx: &App) -> Option<gpui::Entity<StandaloneBoard>> {
    cx.try_global::<GalleryPreview>()
        .and_then(|preview| preview.standalone.as_ref().map(|(view, _)| view.clone()))
}

/// Handles `gallery:<mode>` and `standalone:<cmd>` scenario steps.
pub(in crate::app::services::scenario) fn gallery_step(
    step: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Option<Duration> {
    if let Some(cmd) = step.strip_prefix("standalone:") {
        return handle_standalone_cmd(cmd, window, cx);
    }
    let cmd = step.strip_prefix("gallery:")?;
    if cmd == "close" {
        let _ = cx.update(|cx| {
            if cx.has_global::<GalleryPreview>() {
                cx.remove_global::<GalleryPreview>();
                cx.refresh_windows();
            }
        });
        println!("GALLERY close -> ok");
        return Some(STEP_PAUSE);
    }
    let boards = match cmd {
        "demo" => demo_boards(DEMO_NOW_UNIX),
        "one" => demo_boards(DEMO_NOW_UNIX).into_iter().take(1).collect(),
        "200" => stress_boards(DEMO_NOW_UNIX, 200),
        "empty" => Vec::new(),
        other => {
            println!("GALLERY unknown:{other}");
            return Some(STEP_PAUSE);
        }
    };
    let count = boards.len();
    let loader = Arc::new(FixtureSnapshotLoader);
    let opened = window
        .update(cx, |_, win, cx| {
            let view = cx.new(|cx| {
                let mut gallery = BoardGallery::new(boards, Some(loader), win, cx);
                gallery.set_now_unix(DEMO_NOW_UNIX, cx);
                gallery
            });
            let gallery_weak = view.downgrade();
            let subscription = cx.subscribe(&view, move |_, event: &GalleryEvent, cx| {
                println!("GALLERY-EVENT {event:?}");
                match event {
                    GalleryEvent::OpenFullScreen { id } => {
                        let id = id.clone();
                        let gallery_weak = gallery_weak.clone();
                        cx.defer(move |cx| {
                            if let Some(gallery) = gallery_weak.upgrade() {
                                let _ = window.update(cx, |_, win, cx| {
                                    open_standalone_from_gallery(&gallery, &id, window, win, cx);
                                });
                            }
                        });
                    }
                    GalleryEvent::Close if cx.has_global::<GalleryPreview>() => {
                        cx.remove_global::<GalleryPreview>();
                        cx.refresh_windows();
                    }
                    _ => {}
                }
            });
            win.focus(&view.focus_handle(cx));
            cx.set_global(GalleryPreview {
                view,
                standalone: None,
                _subscription: subscription,
            });
            cx.refresh_windows();
        })
        .is_ok();
    println!("GALLERY {cmd} ({count} boards) -> {opened}");
    Some(STEP_PAUSE * 3)
}

fn open_standalone_from_gallery(
    gallery: &gpui::Entity<BoardGallery>,
    id: &str,
    window_handle: AnyWindowHandle,
    window: &mut Window,
    cx: &mut App,
) {
    let Some((neighbors, index)) = gallery.read(cx).standalone_context(id) else {
        return;
    };
    let loader = gallery.read(cx).snapshot_loader();
    let standalone = cx.new(|cx| {
        let mut view = StandaloneBoard::new(neighbors, index, loader, window, cx);
        view.set_now_unix(DEMO_NOW_UNIX, cx);
        view
    });
    let gallery_weak = gallery.downgrade();
    let sub = cx.subscribe(&standalone, move |_, event: &StandaloneEvent, cx| {
        println!("STANDALONE-EVENT {event:?}");
        if let StandaloneEvent::Back { last_id } = event {
            let last_id = last_id.clone();
            let gallery_weak = gallery_weak.clone();
            cx.defer(move |cx| {
                if cx.has_global::<GalleryPreview>() {
                    cx.global_mut::<GalleryPreview>().standalone = None;
                }
                if let Some(gallery) = gallery_weak.upgrade() {
                    let _ = window_handle.update(cx, |_, win, cx| {
                        gallery.update(cx, |g, cx| g.focus_board(&last_id, win, cx));
                    });
                }
                cx.refresh_windows();
            });
        }
    });
    if cx.has_global::<GalleryPreview>() {
        cx.global_mut::<GalleryPreview>().standalone = Some((standalone, sub));
    }
    cx.refresh_windows();
}

fn handle_standalone_cmd(
    cmd: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Option<Duration> {
    let _ = window.update(cx, |_, _window, cx| {
        let Some(solo) = active_standalone(cx) else {
            return;
        };
        match cmd {
            "mark-fresh" => {
                if let Some(id) = solo.read(cx).current_id().map(str::to_string) {
                    solo.update(cx, |v, cx| v.mark_refreshed(&id, Some(DEMO_NOW_UNIX), cx));
                }
            }
            "page-ask" => {
                solo.update(cx, |v, cx| {
                    v.show_page_ask("Почему просела выручка 18 декабря?", cx)
                });
            }
            "page-ask-long" => {
                solo.update(cx, |v, cx| {
                    v.show_page_ask(
                        "Объясни падение выручки 18 декабря по категориям и регионам, сравни с прошлой неделей и отдельно покажи скрытую финальную строку: END-OF-PROMPT-VISIBLE.",
                        cx,
                    )
                });
            }
            _ => {}
        }
        cx.refresh_windows();
    });
    println!("STANDALONE {cmd} -> ok");
    Some(STEP_PAUSE * 2)
}
