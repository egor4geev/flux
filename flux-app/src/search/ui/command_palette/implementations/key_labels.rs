use gpui::{Action, App, FocusHandle, SharedString, Window};

use crate::base::components as ui;

/// The first key binding of an action where focus was, in the system's notation. Our primary
/// binding is registered first, with the alternates (`home` for cmd-left, `shift-backspace` for
/// backspace) after it. Without a focus, the window's own keys ([`ui::action_binding`]).
pub(in crate::search::ui::command_palette) fn keys_label(
    action: &dyn Action,
    focus: Option<&FocusHandle>,
    window: &Window,
    cx: &App,
) -> Option<SharedString> {
    let binding = match focus {
        Some(focus) => window
            .bindings_for_action_in(action, focus)
            .first()
            .cloned(),
        None => ui::action_binding(action, cx),
    };
    binding.map(|binding| ui::shortcut_label(&binding))
}
