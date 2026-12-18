//! The keys of navigation, and a click with ⌘.

use gpui::prelude::*;
use gpui::{App, Context, Div, KeyBinding, MouseDownEvent, Window, actions};

use crate::editor::model::navigation::{
    current_place, find_usages, go_to_definition, go_to_place, reformat, rename_symbol, word_at,
};
use crate::editor::{Editor, rename};
use crate::workspace::Workspace;

actions!(
    navigation,
    [
        GoToDefinition,
        FindUsages,
        ReformatCode,
        RenameSymbol,
        NavigateBack,
        NavigateForward,
    ]
);

pub fn init(cx: &mut App) {
    let editor = Some("Editor");
    let workspace = Some("Workspace");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-b", GoToDefinition, editor),
            KeyBinding::new("alt-f7", FindUsages, editor),
            KeyBinding::new("cmd-alt-l", ReformatCode, editor),
            KeyBinding::new("shift-f6", RenameSymbol, editor),
            KeyBinding::new("cmd-[", NavigateBack, workspace),
            KeyBinding::new("cmd-]", NavigateForward, workspace),
            KeyBinding::new("cmd-alt-left", NavigateBack, workspace),
            KeyBinding::new("cmd-alt-right", NavigateForward, workspace),
        ],
    );
    rename::init(cx);
}

/// Registers the workspace actions of this module.
pub fn actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(go_to_definition))
        .on_action(cx.listener(find_usages))
        .on_action(cx.listener(reformat))
        .on_action(cx.listener(rename_symbol))
        .on_action(cx.listener(|this, _: &NavigateBack, window, cx| {
            let current = current_place(this, cx);
            if let Some(place) = this.navigation.back(current) {
                go_to_place(this, place, window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &NavigateForward, window, cx| {
            let current = current_place(this, cx);
            if let Some(place) = this.navigation.forward(current) {
                go_to_place(this, place, window, cx);
            }
        }))
}

/// From `Editor::on_mouse_down`: cmd-click on a plugin's link goes to its plugin, on a word — to
/// its definition. `true` if handled.
pub fn cmd_click(
    editor: &mut Editor,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<Editor>,
) -> bool {
    let modifiers = event.modifiers;
    if !crate::base::keymap::secondary_alone(crate::base::keymap::KeyOs::current(), &modifiers)
        || event.click_count != 1
    {
        return false;
    }
    let text = editor.document.text();
    let Some(position) = editor
        .layout
        .as_ref()
        .map(|layout| layout.position_for_point(text, event.position))
    else {
        return false;
    };
    // A plugin's link (part 10.3, `TRACK-142`) goes to its plugin.
    if let Some((_, link)) = crate::editor::hover::plugin_link_at(editor, position) {
        let store = editor
            .plugins
            .as_ref()
            .map(|store| store.entity_id())
            .or_else(|| crate::base::links::store_of(window, cx));
        crate::base::links::activate(&link, store, cx);
        return true;
    }
    // Away from words (spaces, punctuation, past the end of a line) it is an ordinary click.
    let Some(word) = word_at(text, position) else {
        return false;
    };
    // Right after the last letter counts as on the word; the request goes from inside it.
    let position = position.min(word.end - 1);
    editor.click_caret(position, cx);
    window.dispatch_action(Box::new(GoToDefinition), cx);
    true
}
