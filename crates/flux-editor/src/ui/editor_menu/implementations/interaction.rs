use crate::Editor;
use crate::ui::editor_menu::{MenuBuilder, OpenMenu};
use flux_base::context_menu::ContextMenu;
use gpui::{
    App, Context, DismissEvent, Entity, Focusable, MouseDownEvent, Pixels, Point, Window, point,
};
impl gpui::Global for MenuBuilder {}

pub fn init(
    build: fn(&Editor, &mut Window, &mut Context<Editor>) -> Entity<ContextMenu>,
    cx: &mut App,
) {
    cx.set_global(MenuBuilder { build });
    super::key_bindings::bind_keys(cx);
}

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
    // The click would give the focus back to the text after the menu took it: Esc and the arrows
    // would never reach the menu.
    window.prevent_default();
    if event.position.x < layout.text_bounds.left() {
        return crate::blame::secondary_click(editor, event, window, cx);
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
pub(in crate::ui::editor_menu) fn show_at_caret(
    editor: &mut Editor,
    window: &mut Window,
    cx: &mut Context<Editor>,
) {
    let head = editor.document.selection().primary().head;
    let position = match crate::popup::anchor(editor, head) {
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
    let build = cx.global::<MenuBuilder>().build;
    let menu = build(editor, window, cx);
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
