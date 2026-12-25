//! The shortcuts of a view's buttons (API 0.12): they work while the keyboard is in the window.

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::ElementKind;
use gpui::{App, Context, KeybindingKeystroke, Keystroke, SharedString, Window};

use crate::base::keymap::{keystroke_label, system_keys};
use crate::ui::view::PluginView;

impl PluginView {
    /// Listens to the keyboard once a view with a shortcut has come.
    pub(in crate::ui::view) fn watch_shortcuts(&mut self, cx: &mut Context<Self>) {
        let any = self.styles.values().any(|style| style.keys.is_some());
        if !any || self.shortcuts.is_some() {
            return;
        }
        let view = cx.weak_entity();
        self.shortcuts = Some(cx.intercept_keystrokes(move |event, window, cx| {
            let pressed = view.update(cx, |view, cx| {
                view.press_by_keys(&event.keystroke, window, cx)
            });
            if pressed.unwrap_or(false) {
                cx.stop_propagation();
            }
        }));
    }

    /// Presses the button with these keys; false — there is none, or the keyboard is elsewhere.
    fn press_by_keys(&self, typed: &Keystroke, window: &Window, cx: &mut Context<Self>) -> bool {
        if !self.visible || !self.contains_focus(window, cx) {
            return false;
        }
        let Some(view) = &self.view else {
            return false;
        };
        let pressed = self.styles.iter().find_map(|(&index, style)| {
            let wanted = keystroke(style.keys.as_deref()?)?;
            let element = view.elements.get(index)?;
            let ElementKind::Button(spec) = &element.kind else {
                return None;
            };
            let ready = spec.enabled && !spec.busy;
            (ready && typed.should_match(&KeybindingKeystroke::from_keystroke(wanted)))
                .then(|| element.id.clone())
        });
        if let Some(id) = &pressed {
            self.emit(id, UiEvent::Clicked, cx);
        }
        pressed.is_some()
    }

    /// The button's shortcut as the system writes it.
    pub(in crate::ui::view) fn shortcut_label(&self, index: usize) -> Option<SharedString> {
        let keys = keystroke(self.styles.get(&index)?.keys.as_deref()?)?;
        Some(keystroke_label(&keys.modifiers, &keys.key).into())
    }

    /// The view is in sight and has the keyboard.
    pub fn contains_focus(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
    }
}

/// A shortcut of a manifest's kind — macOS keys — in the system's keys; none when it isn't one with
/// ⌘, ⌃ or ⌥ or a function key: plain letters are for typing.
fn keystroke(keys: &str) -> Option<Keystroke> {
    let keystroke = Keystroke::parse(&system_keys(keys)).ok()?;
    let modifiers = &keystroke.modifiers;
    let function = keystroke
        .key
        .strip_prefix('f')
        .is_some_and(|number| number.parse::<u8>().is_ok());
    (modifiers.platform || modifiers.control || modifiers.alt || function).then_some(keystroke)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_needs_a_modifier() {
        assert!(keystroke("cmd-n").is_some());
        assert!(keystroke("alt-shift-n").is_some());
        assert!(keystroke("f5").is_some());
        assert!(keystroke("n").is_none());
        assert!(keystroke("shift-n").is_none());
        assert!(keystroke("enter").is_none());
        assert!(keystroke("no-such-key-").is_none());
    }
}
