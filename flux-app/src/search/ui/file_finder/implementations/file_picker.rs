use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use flux_search::{PathMatcher, walk_files};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::prelude::*;
use gpui::{
    AnyElement, AppContext, Context, DismissEvent, SharedString, WeakEntity, Window, div, px,
};

use crate::base::icons::file_icon;
use crate::base::picker::{Picker, PickerDelegate, highlighted_text};
use crate::base::theme::{self, Theme};
use crate::i18n::tr;
use crate::search::ui::file_finder::{FileFinder, PathRow, footer_text};
use crate::workspace::Workspace;

/// Redraws on nucleo signals happen at most once per frame.
const REFRESH_INTERVAL: Duration = Duration::from_millis(16);

impl FileFinder {
    /// Immediately starts walking the project in the background.
    pub(in crate::search::ui::file_finder) fn new(
        root: PathBuf,
        workspace: WeakEntity<Workspace>,
        cx: &mut Context<Picker<Self>>,
    ) -> Self {
        // nucleo calls `notify` from its own threads for every added path and every computed
        // result; each call goes into a channel, and the UI task coalesces them.
        let (notify, mut signals) = mpsc::unbounded::<()>();
        let matcher = PathMatcher::new(Arc::new(move || {
            notify.unbounded_send(()).ok();
        }));
        let refresh = cx.spawn(async move |picker, cx| {
            while signals.next().await.is_some() {
                while signals.try_recv().is_ok() {}
                let refreshed = picker.update(cx, |picker, cx| {
                    picker.delegate.matcher.tick();
                    cx.notify();
                });
                if refreshed.is_err() {
                    break;
                }
                cx.background_executor().timer(REFRESH_INTERVAL).await;
            }
        });

        let cancel = Arc::new(AtomicBool::new(false));
        let injector = matcher.injector();
        let walking = cx.background_spawn({
            let (root, cancel) = (root.clone(), cancel.clone());
            // The injector lives until the walk ends: while it is alive, `is_running` considers the
            // list to be still growing.
            async move { walk_files(&root, &cancel, |path| injector.push(path)) }
        });
        let walk = cx.spawn(async move |picker, cx| {
            let summary = walking.await;
            picker
                .update(cx, |picker, cx| {
                    picker.delegate.walk = Some(summary);
                    picker.delegate.matcher.tick();
                    cx.notify();
                })
                .ok();
        });

        Self {
            root,
            workspace,
            matcher,
            walk: None,
            cancel,
            _tasks: [refresh, walk],
        }
    }
}

impl Drop for FileFinder {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl PickerDelegate for FileFinder {
    fn placeholder(&self) -> SharedString {
        tr("Search files by name…").into()
    }

    fn match_count(&self) -> usize {
        self.matcher.match_count()
    }

    fn update_matches(&mut self, query: &str, _: &mut Window, cx: &mut Context<Picker<Self>>) {
        self.matcher.set_query(query);
        self.matcher.tick();
        cx.notify();
    }

    fn confirm(&mut self, index: usize, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(found) = self.matcher.get(index) else {
            return;
        };
        // The finder's paths are `/`-separated: joined in the system's separators.
        let path = flux_platform::join_slashed(&self.root, &found.path);
        cx.emit(DismissEvent);
        self.workspace
            .update(cx, |workspace, cx| {
                workspace.open_files(vec![path], window, cx)
            })
            .ok();
    }

    fn render_match(
        &mut self,
        index: usize,
        _selected: bool,
        _: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(found) = self.matcher.get(index) else {
            return div().into_any_element();
        };
        let row = PathRow::new(&found);
        let file = file_icon(&row.name, &ui);
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_2p5()
            .whitespace_nowrap()
            .child(file.render())
            .child(div().flex_none().child(highlighted_text(
                row.name,
                &row.name_positions,
                ui.match_text,
            )))
            .when(!row.dir.is_empty(), |line| {
                line.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(highlighted_text(row.dir, &row.dir_positions, ui.match_text)),
                )
            })
            .into_any_element()
    }

    fn render_footer(&self, _: &mut Window, _: &mut Context<Picker<Self>>) -> Option<AnyElement> {
        let total = self.matcher.item_count();
        let truncated = self.walk.is_some_and(|walk| walk.truncated);
        let mut footer = footer_text(self.matcher.match_count(), total, truncated);
        if self.walk.is_none() {
            footer.push_str(" · ");
            footer.push_str(tr("indexing…"));
        }
        Some(footer.into_any_element())
    }

    fn empty_message(&self) -> SharedString {
        if self.walk.is_none() {
            tr("Indexing…").into()
        } else {
            tr("No matching files").into()
        }
    }
}
