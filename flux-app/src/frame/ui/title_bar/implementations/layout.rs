use gpui::{
    AnyElement, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled,
    WindowControlArea, div,
};

use crate::base::components::GAP;
use crate::base::keymap::KeyOs;
use crate::workspace::TRAFFIC_LIGHTS_WIDTH;

/// The menu button's distance from the window's left edge on Windows.
pub const MENU_BUTTON_MARGIN: f32 = 6.;

/// Whose title bar Flux draws: the system's it runs on — or Windows', which a UI scenario can show
/// on a Mac (`FLUX_SCENARIO_TITLE_BAR=windows`).
pub fn os() -> KeyOs {
    #[cfg(feature = "scenario")]
    if crate::app::scenario::windows_title_bar() {
        return KeyOs::Windows;
    }
    KeyOs::current()
}

/// The room at the left of the title bar, before the project: the traffic lights' on macOS (none in
/// full screen, where macOS hides them), the menu button's margin on Windows.
pub fn leading(os: KeyOs, fullscreen: bool) -> f32 {
    match os {
        KeyOs::Mac if fullscreen => GAP + 4.,
        KeyOs::Mac => TRAFFIC_LIGHTS_WIDTH,
        KeyOs::Windows => MENU_BUTTON_MARGIN,
    }
}

/// The room at the right end of the title bar: none on Windows, where the window buttons reach the
/// window's edge (and in full screen, without them, the same as on macOS).
pub fn trailing(os: KeyOs, fullscreen: bool) -> f32 {
    match os {
        KeyOs::Windows if !fullscreen => 0.,
        _ => GAP + 2.,
    }
}

/// The title bar as the window's caption (the module's doc): on Windows it moves the window and
/// blocks the mouse for what is beneath it. Nothing on macOS, where the system's transparent title
/// bar is the caption.
pub fn caption<E: InteractiveElement>(os: KeyOs, element: E) -> E {
    match os {
        KeyOs::Mac => element,
        KeyOs::Windows => element
            .occlude()
            .window_control_area(WindowControlArea::Drag),
    }
}

/// Something clickable on the caption: on Windows it blocks the mouse, so it is the window's client
/// area — clicked, with its pointer, instead of moving the window. A press leaves the focus where it
/// was: what a button opens acts on that place and gives the focus back to it.
pub fn clickable<E: InteractiveElement>(os: KeyOs, element: E) -> E {
    let element = element.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
    match os {
        KeyOs::Mac => element,
        KeyOs::Windows => element.occlude(),
    }
}

/// [`clickable`] for an element built elsewhere: on Windows it is wrapped in one that blocks the
/// mouse; on macOS it stays as it is.
pub fn clickable_any(os: KeyOs, element: AnyElement) -> AnyElement {
    match os {
        KeyOs::Mac => element,
        KeyOs::Windows => div()
            .flex_none()
            .flex()
            .items_center()
            .occlude()
            .child(element)
            .into_any_element(),
    }
}

/// A title bar's empty middle on Windows can't take Flux's double click: Windows maximizes the
/// window itself (the module's doc). `true` where Flux handles it, as on macOS.
pub fn handles_double_click(os: KeyOs) -> bool {
    os == KeyOs::Mac
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::ui::title_bar::{WindowButton, window_buttons};

    #[test]
    fn macos_keeps_the_traffic_lights_room_and_no_buttons() {
        assert_eq!(leading(KeyOs::Mac, false), TRAFFIC_LIGHTS_WIDTH);
        assert_eq!(leading(KeyOs::Mac, true), GAP + 4.);
        assert_eq!(trailing(KeyOs::Mac, false), GAP + 2.);
        assert_eq!(trailing(KeyOs::Mac, true), GAP + 2.);
        assert!(window_buttons(KeyOs::Mac, false, true, false).is_empty());
        assert!(handles_double_click(KeyOs::Mac));
    }

    #[test]
    fn windows_has_the_menu_at_the_left_and_the_buttons_at_the_right_edge() {
        assert_eq!(leading(KeyOs::Windows, false), MENU_BUTTON_MARGIN);
        assert!(leading(KeyOs::Windows, false) < TRAFFIC_LIGHTS_WIDTH);
        assert_eq!(trailing(KeyOs::Windows, false), 0.);
        assert!(!handles_double_click(KeyOs::Windows));
        assert_eq!(
            window_buttons(KeyOs::Windows, false, true, false),
            [
                WindowButton::Minimize,
                WindowButton::Maximize,
                WindowButton::Close
            ]
        );
    }

    #[test]
    fn full_screen_has_no_buttons_and_the_usual_margins() {
        assert!(window_buttons(KeyOs::Windows, true, true, false).is_empty());
        assert_eq!(trailing(KeyOs::Windows, true), GAP + 2.);
    }
}
