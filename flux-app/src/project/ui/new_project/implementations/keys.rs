//! The keyboard: ⇥ around the form, ↵ and the space bar do what is under the ring, ⌘↵ creates the project, Esc closes
//! the list of presets first and the form then.

use gpui::{Context, DismissEvent, Focusable, KeyDownEvent, Window};

use crate::project::ui::new_project::{NewProjectForm, Phase, Stop};

impl NewProjectForm {
    pub(in crate::project::ui::new_project) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = &event.keystroke;
        let plain = !keys.modifiers.modified();
        let shift = keys.modifiers.shift && keys.modifiers.number_of_modifiers() == 1;
        let secondary = keys.modifiers.secondary() && keys.modifiers.number_of_modifiers() == 1;
        if self.menu.is_some() {
            self.on_menu_key(&keys.key, plain, window, cx);
            // Nothing under the open list hears its keys.
            return cx.stop_propagation();
        }
        let stop = self.stop_with_keyboard(window, cx);
        match (keys.key.as_str(), stop) {
            ("escape", _) if plain => self.close(cx),
            ("tab", _) if plain || shift => self.step(stop, !shift, window, cx),
            ("enter", _) if secondary => self.create(window, cx),
            ("enter", Stop::Name) if plain => self.create(window, cx),
            ("enter", Stop::Identifier) if plain && self.editing_identifier => {
                self.finish_identifier(window, cx)
            }
            ("enter", Stop::Task) if plain => {
                self.task.update(cx, |task, cx| task.insert("\n", cx));
            }
            ("enter" | "space", _) if plain && self.focus.is_focused(window) => {
                self.press(stop, window, cx)
            }
            ("down" | "up", Stop::Preset) if plain => self.open_menu(window, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn press(&mut self, stop: Stop, window: &mut Window, cx: &mut Context<Self>) {
        match stop {
            Stop::Name | Stop::Task => {}
            Stop::Identifier => self.edit_identifier(window, cx),
            Stop::Location => self.pick_parent(window, cx),
            Stop::Preset => self.open_menu(window, cx),
            Stop::Cancel => self.close(cx),
            Stop::Create => self.create(window, cx),
        }
    }

    /// "Cancel", ×, Esc. While the files are being written there is nothing to go back to.
    pub(in crate::project::ui::new_project) fn close(&mut self, cx: &mut Context<Self>) {
        if !self.is_writing() {
            cx.emit(DismissEvent);
        }
    }

    /// Where the keyboard is: in a field, wherever it was put with the mouse, or on the ring's stop.
    fn stop_with_keyboard(&self, window: &Window, cx: &Context<Self>) -> Stop {
        if self.name.focus_handle(cx).is_focused(window) {
            Stop::Name
        } else if self.identifier.focus_handle(cx).is_focused(window) {
            Stop::Identifier
        } else if self.task.focus_handle(cx).is_focused(window) {
            Stop::Task
        } else {
            self.stop
        }
    }

    fn step(&mut self, from: Stop, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let written = matches!(self.phase, Phase::Created(_));
        let identifier = self.shows_identifier(cx);
        let next = from.step(forward, |stop| match stop {
            Stop::Cancel | Stop::Create => true,
            Stop::Identifier => identifier && !written,
            _ => !written,
        });
        self.go_to(next, window, cx);
    }

    /// Puts the keyboard on `stop`.
    pub(in crate::project::ui::new_project) fn go_to(
        &mut self,
        stop: Stop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop = stop;
        let focus = match stop {
            Stop::Name => self.name.focus_handle(cx),
            Stop::Task => self.task.focus_handle(cx),
            Stop::Identifier if self.editing_identifier => self.identifier.focus_handle(cx),
            _ => self.focus.clone(),
        };
        window.focus(&focus);
        cx.notify();
    }

    /// The ring is on `stop`.
    pub(in crate::project::ui::new_project) fn is_on(&self, stop: Stop, window: &Window) -> bool {
        self.stop == stop && self.focus.is_focused(window)
    }
}
