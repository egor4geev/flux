use crate::agents::actions;
use crate::base::context_menu::ContextMenu;
use crate::base::theme::Theme;
use crate::editor::Editor;
use crate::frame::model::editor_menu::{
    CopyAbsolutePath, CopyFileName, CopyPathFromRoot, CopyReference, OpenInTerminal,
    RevealInFinder, build, copy, facts, reference,
};
use crate::workspace::Workspace;
use gpui::{App, AppContext, Context, Div, Entity, InteractiveElement, Window};

pub fn init(cx: &mut App) {
    crate::editor::editor_menu::init(create_menu, cx);
}

fn create_menu(
    editor: &Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> Entity<ContextMenu> {
    // Back and Forward are the window's.
    let ways = window
        .root::<Workspace>()
        .flatten()
        .map(|workspace| workspace.read(cx).navigation_ways())
        .unwrap_or_default();
    let facts = facts(editor, ways, cx);
    let ui = Theme::ui(cx);
    cx.new(|cx| {
        let menu = build(ContextMenu::new(window, cx), &facts, ui);
        if facts.file && !facts.message {
            editor.append_plugin_items(menu, facts.selection, cx)
        } else {
            menu
        }
    })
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
