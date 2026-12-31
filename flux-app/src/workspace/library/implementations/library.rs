use crate::base::notifications::Notification;
use crate::i18n::tr;
use crate::workspace::{
    Workspace,
    library::{Library, structs::library::Job},
};
use flux_board::{BoardSnapshotLoader, BoardStore, SavedBoardSummary, StoredBoard};
use futures::channel::oneshot;
use gpui::{App, Context, Global, Subscription};
use std::{
    io,
    path::PathBuf,
    sync::{Arc, mpsc},
};

impl Global for Library {}

fn folder() -> Option<PathBuf> {
    let path = |key| {
        std::env::var_os(key)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    };
    if let Some(dir) = path("FLUX_BOARD_LIBRARY_DIR") {
        return Some(dir);
    }
    if let Some(file) =
        path("FLUX_AGENT_SESSIONS_FILE").or_else(|| path("FLUX_CLAUDE_SESSIONS_FILE"))
    {
        return Some(file.with_file_name("saved-boards"));
    }
    if cfg!(any(test, feature = "scenario")) {
        return None;
    }
    Some(flux_platform::paths::support_dir()?.join("saved-boards"))
}

pub(in crate::workspace) fn init(cx: &mut App) {
    flux_board::gallery::init(cx);
    flux_board::standalone::init(cx);
    flux_board::SharedSites::init(cx);
    let store = folder().map(BoardStore::new);
    let writer = store.clone().and_then(|store| {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("board-library".into())
            .spawn(move || {
                for run in rx {
                    run(&store);
                }
            })
            .ok()?;
        Some(tx)
    });
    let failed = writer.is_none();
    cx.set_global(Library {
        rows: Vec::new(),
        store,
        writer,
        failed,
    });
    let result = Library::submit(cx, |store| match store.list_with_sources() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        other => other,
    });
    cx.spawn(async move |cx| {
        let list = result.await;
        cx.update(|cx| {
            let lib = cx.global_mut::<Library>();
            match list {
                Ok(Ok(rows)) => lib.rows = rows,
                _ => lib.failed = true,
            }
        })
        .ok();
    })
    .detach();
    cx.on_app_quit(|cx| {
        let barrier = Library::submit(cx, |_| Ok(()));
        async move {
            let _ = barrier.await;
        }
    })
    .detach();
}

pub(in crate::workspace) fn observe(cx: &mut Context<Workspace>) -> Subscription {
    // A window can disappear during the Undo countdown, dropping the gallery's timer.
    // On quit, wait for this job as well as the app-wide barrier registered at startup.
    cx.on_app_quit(|ws, cx| {
        let pending = ws
            .library
            .pending_delete
            .take()
            .map(|id| Library::submit(cx, move |store| store.delete(&id)));
        async move {
            if let Some(result) = pending {
                let _ = result.await;
            }
        }
    })
    .detach();
    cx.on_release(|ws, cx| {
        if let Some(id) = ws.library.pending_delete.take() {
            let result = Library::submit(cx, {
                let id = id.clone();
                move |store| store.delete(&id)
            });
            cx.spawn(async move |cx| {
                let removed = matches!(result.await, Ok(Ok(())));
                cx.update(|cx| {
                    let lib = cx.global_mut::<Library>();
                    if removed {
                        lib.rows.retain(|(row, _)| row.id != id);
                    } else {
                        lib.failed = true;
                    }
                })
                .ok();
            })
            .detach();
        }
    })
    .detach();
    cx.observe_global::<Library>(|ws, cx| {
        ws.reload_gallery(cx);
        ws.sync_bookmarks(cx);
    })
}

impl Library {
    pub(in crate::workspace::library) fn loader(cx: &App) -> Option<Arc<dyn BoardSnapshotLoader>> {
        Some(Arc::new(cx.global::<Self>().store.clone()?))
    }

    fn submit<T: Send + 'static>(
        cx: &App,
        f: impl FnOnce(&BoardStore) -> io::Result<T> + Send + 'static,
    ) -> oneshot::Receiver<io::Result<T>> {
        let (tx, rx) = oneshot::channel();
        if let Some(writer) = &cx.global::<Self>().writer {
            let _ = writer.send(Box::new(move |store| {
                let _ = tx.send(f(store));
            }));
        }
        rx
    }

    pub(in crate::workspace::library) fn read(
        id: String,
        cx: &App,
    ) -> oneshot::Receiver<io::Result<StoredBoard>> {
        Self::submit(cx, move |store| store.load_board(&id))
    }

    pub(in crate::workspace::library) fn mark(id: String, cx: &App) {
        let now = flux_board::gallery::now_unix_seconds();
        drop(Self::submit(cx, move |store| store.mark_opened(&id, now)));
    }
}

impl Workspace {
    pub(crate) fn saved_board_summaries(&self, cx: &App) -> Vec<SavedBoardSummary> {
        cx.global::<Library>()
            .rows
            .iter()
            .filter(|(s, _)| Some(&s.id) != self.library.pending_delete.as_ref())
            .map(|(s, _)| s.clone())
            .collect()
    }

    pub(in crate::workspace::library) fn change_library(
        &self,
        saving: bool,
        f: impl FnOnce(&BoardStore) -> io::Result<()> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let result = Library::submit(cx, move |store| {
            let change = f(store);
            Ok((change, store.list_with_sources()))
        });
        cx.spawn(async move |weak, cx| {
            let reply = result.await;
            cx.update(|cx| {
                let mut success = false;
                if let Ok(Ok((change, Ok(rows)))) = reply {
                    let lib = cx.global_mut::<Library>();
                    lib.rows = rows;
                    lib.failed = false;
                    success = change.is_ok();
                } else {
                    cx.global_mut::<Library>().failed = true;
                }
                weak.update(cx, |ws, cx| {
                    if !success {
                        let message = if saving {
                            tr("Couldn’t save the board")
                        } else {
                            tr("Couldn’t update the gallery")
                        };
                        ws.notify(Notification::error(message), cx);
                    } else if saving {
                        ws.notify(Notification::info(tr("Board saved")), cx);
                    }
                })
                .ok();
            })
            .ok();
        })
        .detach();
    }
}
