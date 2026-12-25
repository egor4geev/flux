use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, ElementId, FontWeight, SharedString, Window, px};

use crate::api::ButtonRole;
use crate::components as ui;
use crate::theme::UiColors;
use crate::ui::sheet::SheetButton;
use crate::ui::sheet::implementations::walking::stop;

const HEIGHT: f32 = 30.;

const PADDING: f32 = 13.;

impl SheetButton {
    /// A quiet button.
    pub fn new(
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            role: ButtonRole::Normal,
            main: false,
            enabled: true,
            left: false,
            ring: false,
            on_click: Rc::new(on_click),
        }
    }

    /// The main button: the dialog's action, on the accent.
    pub fn main(
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            role: ButtonRole::Primary,
            main: true,
            ..Self::new(label, on_click)
        }
    }

    /// What it takes away doesn't come back: the label of a quiet button is red, the main one is red all over.
    pub fn danger(mut self) -> Self {
        self.role = ButtonRole::Danger;
        self
    }

    /// Unavailable, it is dimmed and does nothing.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// At the left end of the strip, away from the others: another way out ("Don't Save", "Abort…").
    pub fn left(mut self) -> Self {
        self.left = true;
        self
    }

    /// Puts the ring on it: a dialog that walks its buttons itself.
    pub fn ring(mut self, ring: bool) -> Self {
        self.ring = ring;
        self
    }

    /// `stops` — Tab stops at it.
    pub(in crate::ui::sheet) fn draw(self, stops: bool, ui: UiColors) -> AnyElement {
        let id = ElementId::Name(self.label.clone());
        let ring = ElementId::NamedChild(Box::new(id.clone()), "ring".into());
        let danger = self.role == ButtonRole::Danger;
        let button = match (self.main, danger) {
            (true, true) => ui::danger_button(id, self.label, self.enabled, ui),
            (true, false) => ui::primary_button(id, self.label, self.enabled, ui),
            (false, _) => ui::text_button(id, self.label, danger, ui),
        };
        let button = button
            .h(px(HEIGHT))
            .px(px(PADDING))
            .font_weight(FontWeight::MEDIUM);
        let on_click = self.on_click;
        let button = if self.enabled {
            button.on_click(move |event, window, cx| on_click(event, window, cx))
        } else {
            button.opacity(ui::UNAVAILABLE_OPACITY)
        };
        let button = if stops && self.enabled {
            stop(button, ui)
        } else {
            button
        };
        // The ring moves with the keys: it comes in around the next button as the last fades.
        ui::focus_halo(button, ring, self.ring, ui).into_any_element()
    }
}
