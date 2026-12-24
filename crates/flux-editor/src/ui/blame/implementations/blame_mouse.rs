//! The mouse over the column: the commit's popup, the menu.

use std::time::Duration;

use flux_git_store::actions as git;
use gpui::prelude::*;
use gpui::{
    Context, DismissEvent, Entity, Focusable, MouseDownEvent, MouseMoveEvent, Pixels, Point, Window,
};

use crate::Editor;
use crate::ui::blame::{
    CommitPopup, CopyAnnotationRevision, GutterMenu, ShowAnnotationDiff, ShowAnnotationInLog, hit,
};
use flux_base::context_menu::ContextMenu;
use flux_base::i18n::tr;
use flux_base::icons::IconName;

/// The commit popup shows after the mouse rests on an annotation this long, and hides this long
/// after it left (time to move onto the popup).
const POPUP_SHOW_DELAY: Duration = Duration::from_millis(350);

const POPUP_HIDE_DELAY: Duration = Duration::from_millis(250);

// --- Mouse ---

/// A left click on an annotation: what can be done with its commit. `true` — the click was taken.
pub fn mouse_down(
    editor: &mut Editor,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> bool {
    let Some((_, commit)) = hit(editor, event.position) else {
        return false;
    };
    if commit.is_some() {
        open_menu(editor, commit, event.position, window, cx);
    }
    true
}

/// The mouse moved over the editor: the commit under it is highlighted, its popup comes after a
/// moment; off the column, the popup goes a moment later (unless the mouse is on it).
pub fn mouse_moved(editor: &mut Editor, event: &MouseMoveEvent, cx: &mut Context<Editor>) {
    let hit = hit(editor, event.position);
    let Some(annotations) = editor.blame.annotations.as_mut() else {
        return;
    };
    let (line, commit) = match hit {
        Some((line, Some(commit))) => (line, commit),
        _ => {
            if annotations.hovered.take().is_some() {
                cx.notify();
            }
            if annotations.popup.is_some() && annotations.popup_task.is_none() {
                annotations.popup_task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(POPUP_HIDE_DELAY).await;
                    this.update(cx, |editor, cx| {
                        if let Some(annotations) = editor.blame.annotations.as_mut() {
                            annotations.popup_task = None;
                            if !annotations.popup_hovered && annotations.hovered.is_none() {
                                annotations.popup = None;
                                cx.notify();
                            }
                        }
                    })
                    .ok();
                }));
            }
            return;
        }
    };
    if annotations.hovered == Some(commit) {
        return;
    }
    annotations.hovered = Some(commit);
    cx.notify();
    if annotations
        .popup
        .as_ref()
        .is_some_and(|popup| popup.commit == commit)
    {
        return;
    }
    // Another commit: its popup takes the shown one's place (gliding there), or comes after a
    // moment.
    let immediate = annotations.popup.is_some();
    annotations.popup_task = Some(cx.spawn(async move |this, cx| {
        if !immediate {
            cx.background_executor().timer(POPUP_SHOW_DELAY).await;
        }
        this.update(cx, |editor, cx| {
            if let Some(annotations) = editor.blame.annotations.as_mut() {
                annotations.popup_task = None;
                if annotations.hovered == Some(commit) {
                    annotations.popup = Some(CommitPopup { commit, line });
                    load_message(editor, commit, cx);
                    cx.notify();
                } else if !annotations.popup_hovered && annotations.popup.take().is_some() {
                    // The mouse went on before it came: the popup of the commit before goes too.
                    cx.notify();
                }
            }
        })
        .ok();
    }));
}

/// Reads a commit's whole message for its popup (once).
fn load_message(editor: &mut Editor, commit: usize, cx: &mut Context<Editor>) {
    let Some(annotations) = editor.blame.annotations.as_ref() else {
        return;
    };
    if annotations.messages.contains_key(&commit) {
        return;
    }
    let Some(oid) = annotations.commits.get(commit).map(|c| c.oid.clone()) else {
        return;
    };
    let repo = annotations.repo.clone();
    let version = annotations.version;
    cx.spawn(async move |this, cx| {
        let details = cx
            .background_executor()
            .spawn(async move { flux_git::log::commit_details(&repo, &oid) })
            .await;
        let Ok(details) = details else {
            return;
        };
        this.update(cx, |editor, cx| {
            if let Some(annotations) = editor.blame.annotations.as_mut()
                && annotations.version == version
            {
                annotations.messages.insert(commit, details.message);
                cx.notify();
            }
        })
        .ok();
    })
    .detach();
}

/// The right button in the gutter: its menu at the mouse.
pub fn secondary_click(
    editor: &mut Editor,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    if editor.message.is_some() || editor.read_only {
        return;
    }
    let Some(layout) = editor.layout.as_ref() else {
        return;
    };
    if event.position.x >= layout.text_bounds.left() {
        return;
    }
    let commit = hit(editor, event.position).and_then(|(_, commit)| commit);
    open_menu(editor, commit, event.position, window, cx);
}

/// The menu of a commit in the column; `None` — of the gutter itself.
fn open_menu(
    editor: &mut Editor,
    commit: Option<usize>,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let on = editor.blame.annotations.is_some();
    let mut title = None;
    if let Some(annotations) = editor.blame.annotations.as_mut() {
        annotations.menu_commit = commit;
        annotations.popup = None;
        annotations.popup_task = None;
        title = commit
            .and_then(|commit| annotations.commits.get(commit))
            .map(|commit| {
                let short: String = commit.oid.chars().take(7).collect();
                format!("{short} · {}", commit.summary)
            });
    }
    let history = editor.document.path().map(|path| git::ShowHistory {
        path: path.to_path_buf(),
        lines: None,
    });
    window.focus(&editor.focus_handle);
    let menu = cx.new(|cx| {
        let mut menu = ContextMenu::new(window, cx);
        if !on {
            return menu.entry(tr("Annotate with Git Blame"), git::Annotate);
        }
        if let Some(title) = title {
            menu = menu
                .title(title)
                .entry(tr("Copy Revision Number"), CopyAnnotationRevision)
                .icon(IconName::Copy)
                .entry(tr("Show Diff"), ShowAnnotationDiff)
                .icon(IconName::Diff)
                .entry(tr("Show in Git Log"), ShowAnnotationInLog)
                .icon(IconName::GitLog);
            if let Some(history) = history {
                menu = menu
                    .entry(tr("File History"), history)
                    .icon(IconName::History);
            }
            menu = menu.separator();
        }
        // The action of ⌥⌘A: the menu shows its key.
        menu.entry(tr("Close Annotations"), git::Annotate)
            .icon(IconName::Hidden)
    });
    let focus = menu.focus_handle(cx);
    let subscriptions = [
        cx.subscribe_in(
            &menu,
            window,
            |editor, menu, _: &DismissEvent, window, cx| close_menu(editor, menu, window, cx),
        ),
        cx.on_focus_out(&focus, window, {
            let menu = menu.clone();
            move |editor, _, window, cx| close_menu(editor, &menu, window, cx)
        }),
    ];
    window.focus(&focus);
    editor.blame.menu = Some(GutterMenu {
        menu,
        position,
        _subscriptions: subscriptions,
    });
    cx.notify();
}

fn close_menu(
    editor: &mut Editor,
    menu: &Entity<ContextMenu>,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    if editor
        .blame
        .menu
        .as_ref()
        .is_none_or(|open| open.menu != *menu)
    {
        return;
    }
    let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
    editor.blame.menu = None;
    if had_focus {
        window.focus(&editor.focus_handle);
    }
    cx.notify();
}
