use std::fs;
use std::path::{Path, PathBuf};

use flux_fs::remap;
use gpui::{Context, Entity, Focusable, Window, prelude::*};

use super::{TabItem, Workspace, canonical, restore_focus};
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::editor::{self, Editor};
use crate::i18n::{tr, trf};
use crate::media::image_view::ImageView;

impl Workspace {
    /// Files changed on disk (`None` — any may have: the window was activated, events were lost):
    /// an open document without unsaved changes takes the new content, as one edit that ⌘Z undoes;
    /// one with unsaved changes keeps them, and the status bar says the file changed.
    pub(crate) fn sync_documents(&mut self, paths: Option<Vec<PathBuf>>, cx: &mut Context<Self>) {
        self.sync_images(paths.as_deref(), cx);
        let editors: Vec<(Entity<Editor>, PathBuf)> = self
            .editors(cx)
            .into_iter()
            .filter_map(|editor| {
                let path = editor.read(cx).document().path()?.to_path_buf();
                let affected = paths.as_ref().is_none_or(|paths| paths.contains(&path));
                affected.then_some((editor, path))
            })
            .collect();
        if editors.is_empty() {
            return;
        }
        let known: Vec<Option<std::time::SystemTime>> = editors
            .iter()
            .map(|(editor, _)| editor.read(cx).disk_mtime())
            .collect();
        let paths: Vec<PathBuf> = editors.iter().map(|(_, path)| path.clone()).collect();
        // Only files written since the editor last saw them are read; unreadable or missing ones are
        // left alone: deletion has its own path (the tree, git).
        let read = cx.background_spawn(async move {
            paths
                .into_iter()
                .zip(known)
                .map(|(path, known)| {
                    let mtime = editor::file_mtime(&path)?;
                    if Some(mtime) == known {
                        return None;
                    }
                    Some((mtime, fs::read_to_string(&path).ok()?))
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let contents = read.await;
            this.update(cx, |this, cx| {
                for ((editor, _), read) in editors.into_iter().zip(contents) {
                    let Some((mtime, content)) = read else {
                        continue;
                    };
                    let (same, modified) = {
                        let document = editor.read(cx).document();
                        (document.text() == content.as_str(), document.is_modified())
                    };
                    editor.update(cx, |editor, _| editor.set_disk_mtime(Some(mtime)));
                    if same {
                        continue;
                    }
                    if modified {
                        let name = editor.read(cx).document().display_name();
                        let notification =
                            Notification::warning(trf("“{0}” changed on disk", &[&name]))
                                .body(tr("Your unsaved changes are kept"))
                                .group(NotificationGroup::Files);
                        this.notify(notification, cx);
                        continue;
                    }
                    editor.update(cx, |editor, cx| editor.reload(&content, cx));
                }
            })
            .ok();
        })
        .detach();
    }

    /// Pictures whose files changed on disk are read again (`None` — any may have).
    fn sync_images(&mut self, paths: Option<&[PathBuf]>, cx: &mut Context<Self>) {
        for view in self.image_views(cx) {
            let affected = view.read(cx).path().is_some_and(|path| {
                paths.is_none_or(|paths| paths.iter().any(|changed| canonical(changed) == path))
            });
            if affected {
                view.update(cx, |view, cx| view.reload_if_changed(cx));
            }
        }
    }

    /// A file or directory was moved (renamed, or moved within the tree): the open documents inside
    /// it are switched to the new paths.
    pub(crate) fn documents_moved(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        self.breakpoints_moved(from, to, cx);
        let views: Vec<Entity<ImageView>> = self
            .tabs
            .iter()
            .filter_map(|tab| tab.item.image().cloned())
            .collect();
        for view in views {
            let moved = view.read(cx).path().and_then(|path| remap(path, from, to));
            if let Some(path) = moved {
                view.update(cx, |view, cx| view.set_path(path, cx));
            }
        }
        for editor in self.editors(cx) {
            let moved = editor
                .read(cx)
                .document()
                .path()
                .and_then(|path| remap(path, from, to));
            if let Some(path) = moved {
                editor.update(cx, |editor, cx| editor.set_path(path, cx));
            }
        }
    }

    /// The user moved files to the Trash: their breakpoints go with them. Those of a file that git
    /// took away wait for it ([`Self::documents_removed`]): it comes back with its branch.
    pub(super) fn files_deleted(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.breakpoints_deleted(paths, cx);
        self.documents_removed(paths, window, cx);
    }

    /// Files are gone: their tabs are closed. Modified ones stay open, so edits are not lost; saving
    /// will recreate the file.
    pub(super) fn documents_removed(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Closing a tab activates the adjacent one and moves focus into it, but here the deletion
        // came from the tree, so focus must stay there (unless it was in the closed tab).
        let mut keep_focus = window.focused(cx);
        let mut kept = false;
        let pictures: Vec<Entity<ImageView>> = self
            .tabs
            .iter()
            .filter_map(|tab| tab.item.image().cloned())
            .filter(|view| {
                view.read(cx)
                    .path()
                    .is_some_and(|path| paths.iter().any(|removed| path.starts_with(removed)))
            })
            .collect();
        for view in pictures {
            if keep_focus.as_ref() == Some(&view.focus_handle(cx)) {
                keep_focus = None;
            }
            self.close_item(TabItem::Image(view), window, cx);
        }
        for editor in self.editors(cx) {
            let (removed, modified) = {
                let document = editor.read(cx).document();
                let removed = document
                    .path()
                    .is_some_and(|path| paths.iter().any(|removed| path.starts_with(removed)));
                (removed, document.is_modified())
            };
            match (removed, modified) {
                (true, true) => kept = true,
                (true, false) => {
                    if keep_focus.as_ref() == Some(&editor.focus_handle(cx)) {
                        keep_focus = None;
                    }
                    self.remove_tab(&editor, window, cx)
                }
                _ => {}
            }
        }
        restore_focus(keep_focus, window);
        if kept {
            let notification = Notification::info(tr(
                "Deleted files with unsaved changes stay open — save to restore them",
            ))
            .group(NotificationGroup::Files);
            self.notify(notification, cx);
        }
    }
}
