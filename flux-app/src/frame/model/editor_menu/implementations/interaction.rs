use std::path::Path;

use flux_plugin::manifest::MenuLocation;
use gpui::{
    AppContext, Context, DismissEvent, Div, Entity, Focusable, InteractiveElement, MouseDownEvent,
    Pixels, Point, Window, point,
};

use crate::agents::actions;
use crate::base::context_menu::ContextMenu;
use crate::base::theme::Theme;
use crate::editor::Editor;
use crate::frame::model::editor_menu::{
    CopyAbsolutePath, CopyFileName, CopyPathFromRoot, CopyReference, OpenInTerminal, OpenMenu,
    RevealInFinder, build, copy, facts, reference,
};
use crate::plugins::menus::MenuTarget;
use crate::workspace::Workspace;

/// The right button in the editor: the gutter's menu or the text's.
pub fn secondary_click(
    editor: &mut Editor,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let Some(layout) = editor.layout.as_ref() else {
        return;
    };
    if event.position.x < layout.text_bounds.left() {
        return crate::editor::blame::secondary_click(editor, event, window, cx);
    }
    let position = layout.position_for_point(editor.document.text(), event.position);
    let in_selection =
        editor.document.selection().ranges().iter().any(|range| {
            range.from() != range.to() && (range.from()..=range.to()).contains(&position)
        });
    window.focus(&editor.focus_handle);
    if !in_selection {
        editor.click_caret(position, cx);
    }
    open(editor, event.position, window, cx);
}

/// ⇧F10: the menu under the caret.
pub(in crate::frame::model::editor_menu) fn show_at_caret(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let head = editor.document.selection().primary().head;
    let position = match crate::editor::popup::anchor(editor, head) {
        Some(anchor) => point(anchor.x, anchor.line_bottom),
        None => match editor.layout.as_ref() {
            Some(layout) => layout.text_bounds.origin,
            None => return,
        },
    };
    open(editor, position, window, cx);
}

fn open(
    editor: &mut Editor,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let facts = facts(editor, cx);
    // The plugins' items, for a document with a file (not a commit message).
    let plugins = editor
        .plugins
        .as_ref()
        .and_then(|plugins| plugins.upgrade())
        .filter(|_| facts.file && !facts.message);
    let target = MenuTarget {
        location: MenuLocation::Editor,
        selection: facts.selection,
        paths: editor
            .document
            .path()
            .map(Path::to_path_buf)
            .into_iter()
            .collect(),
    };
    let ui = Theme::ui(cx);
    let menu = cx.new(|cx| {
        let menu = build(ContextMenu::new(window, cx), &facts, ui);
        match &plugins {
            Some(plugins) => crate::plugins::menus::append(menu, plugins, &target, cx),
            None => menu,
        }
    });
    let focus = menu.focus_handle(cx);
    let subscriptions = [
        cx.subscribe_in(
            &menu,
            window,
            |editor, menu, _: &DismissEvent, window, cx| close(editor, menu, window, cx),
        ),
        cx.on_focus_out(&focus, window, {
            let menu = menu.clone();
            move |editor, _, window, cx| close(editor, &menu, window, cx)
        }),
    ];
    window.focus(&focus);
    editor.menu.open = Some(OpenMenu {
        menu,
        position,
        _subscriptions: subscriptions,
    });
    cx.notify();
}

/// Closes the menu (if it is still the same one); Esc in the menu returns focus to the editor.
fn close(
    editor: &mut Editor,
    menu: &Entity<ContextMenu>,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    if editor
        .menu
        .open
        .as_ref()
        .is_none_or(|open| open.menu != *menu)
    {
        return;
    }
    let had_focus = menu.focus_handle(cx).contains_focused(window, cx);
    editor.menu.open = None;
    if had_focus {
        window.focus(&editor.focus_handle);
    }
    cx.notify();
}

/// The open menu over the window, drawn in every frame: a closed one fades out toward its click.
pub fn render(editor: &Editor) -> Option<gpui::AnyElement> {
    let open = editor.menu.open.as_ref();
    Some(ContextMenu::slot(
        "editor-menu",
        open.map(|open| (&open.menu, open.position)),
    ))
}

/// The window's handlers of the menu's file items: they act on the active document.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &CopyAbsolutePath, _, cx| {
        copy(this, cx, |path, _, _| {
            Some(path.to_string_lossy().into_owned())
        })
    }))
    .on_action(cx.listener(|this, _: &CopyPathFromRoot, _, cx| {
        copy(this, cx, |path, root, _| {
            Some(actions::cli_path(path, root))
        })
    }))
    .on_action(cx.listener(|this, _: &CopyFileName, _, cx| {
        copy(this, cx, |path, _, _| {
            Some(path.file_name()?.to_string_lossy().into_owned())
        })
    }))
    .on_action(cx.listener(|this, _: &CopyReference, _, cx| {
        copy(this, cx, |path, root, line| {
            Some(reference(path, root, line?))
        })
    }))
    .on_action(cx.listener(|this, _: &RevealInFinder, _, cx| {
        if let Some(path) = this.active_path(cx) {
            cx.reveal_path(&path);
        }
    }))
    .on_action(cx.listener(|this, _: &OpenInTerminal, window, cx| {
        if let Some(dir) = this
            .active_path(cx)
            .and_then(|path| Some(path.parent()?.to_path_buf()))
        {
            this.open_terminal_in(dir, window, cx);
        }
    }))
}
