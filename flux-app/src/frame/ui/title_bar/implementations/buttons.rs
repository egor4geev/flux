use gpui::{Hsla, InteractiveElement, IntoElement, ParentElement, Styled, div, px, rgb, white};

use crate::base::icons::icon;
use crate::base::keymap::KeyOs;
use crate::base::theme::UiColors;
use crate::frame::ui::title_bar::WindowButton;

/// A window button's width at 100 %, as Windows 11 draws its own.
pub const WINDOW_BUTTON_WIDTH: f32 = 46.;

/// The glyph of a window button: an icon whose drawing is Windows' 10 × 10 glyph in the middle.
const WINDOW_GLYPH_SIZE: f32 = 16.;

/// The close button under the pointer: the system's red, the same in every theme, as on every
/// Windows 11 window — not a color of Flux's themes.
const CLOSE_HOVER: u32 = 0xC42B1C;

/// The window buttons at the right end of the title bar: none on macOS (the system's traffic
/// lights) and in full screen; on Windows minimize, maximize — restore once maximized — for a
/// window that can be resized (Windows gives the others no maximize), and close.
pub fn window_buttons(
    os: KeyOs,
    fullscreen: bool,
    resizable: bool,
    maximized: bool,
) -> Vec<WindowButton> {
    if os != KeyOs::Windows || fullscreen {
        return Vec::new();
    }
    let mut buttons = vec![WindowButton::Minimize];
    if resizable {
        buttons.push(if maximized {
            WindowButton::Restore
        } else {
            WindowButton::Maximize
        });
    }
    buttons.push(WindowButton::Close);
    buttons
}

/// The window buttons as Windows 11 draws them: the title bar's full height, 46 px wide (at the
/// interface scale), a 10 px glyph of 1 px lines in the middle; a subtle hover, and the system's
/// red with a white glyph under the pointer for close. They have no click handlers: gpui hands the
/// press to Windows (`handle_nc_mouse_up_msg`), which minimizes, maximizes, restores and closes —
/// closing goes through the window's `on_window_should_close`, as Alt+F4 does.
pub fn render_window_buttons(
    buttons: Vec<WindowButton>,
    ui: UiColors,
) -> Option<impl IntoElement + use<>> {
    if buttons.is_empty() {
        return None;
    }
    let close_hover: Hsla = rgb(CLOSE_HOVER).into();
    Some(
        div()
            .flex_none()
            .h_full()
            .flex()
            .children(buttons.into_iter().map(move |button| {
                let close = button == WindowButton::Close;
                let group = button.id();
                div()
                    .id(group)
                    .group(group)
                    // The press goes to Windows, not to what is beneath (the module's doc).
                    .occlude()
                    .window_control_area(button.area())
                    .flex_none()
                    .w(px(WINDOW_BUTTON_WIDTH))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(move |style| style.bg(if close { close_hover } else { ui.hover }))
                    .child(
                        icon(button.icon(), ui.text_muted)
                            .size(px(WINDOW_GLYPH_SIZE))
                            .group_hover(group, move |style| {
                                style.text_color(if close { white() } else { ui.foreground })
                            }),
                    )
            })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::icons::IconName;
    use gpui::WindowControlArea;

    #[test]
    fn a_maximized_window_offers_restore() {
        let buttons = window_buttons(KeyOs::Windows, false, true, true);
        assert_eq!(buttons[1], WindowButton::Restore);
        assert_eq!(buttons[1].area(), WindowControlArea::Max);
        assert_eq!(buttons[1].icon(), IconName::WindowRestore);
    }

    #[test]
    fn a_fixed_size_window_has_no_maximize() {
        // The welcome guide: Windows gives a window that can't be resized no maximize box.
        assert_eq!(
            window_buttons(KeyOs::Windows, false, false, false),
            [WindowButton::Minimize, WindowButton::Close]
        );
    }

    #[test]
    fn every_button_takes_its_own_area() {
        assert_eq!(WindowButton::Minimize.area(), WindowControlArea::Min);
        assert_eq!(WindowButton::Maximize.area(), WindowControlArea::Max);
        assert_eq!(WindowButton::Close.area(), WindowControlArea::Close);
    }
}
