//! Drawing an icon: by name, at a path, as a glyph, the chevron.

use gpui::prelude::*;
use gpui::{Hsla, SharedString, Svg, img, px, svg};

use crate::base::model::icons::{GEMINI_LOGO, IconName};

/// Default icon size, to fit a list row and 13 px text.
pub const ICON_SIZE: f32 = 16.;

/// An icon of size [`ICON_SIZE`] in color `color`. The color is required: gpui paints an SVG only
/// with the element's own color, which is not inherited from the parent (without a color the icon
/// is invisible). To change the color when the parent is hovered, use `group_hover` on the icon
/// itself.
pub fn icon(name: IconName, color: Hsla) -> Svg {
    svg()
        .path(name.path())
        .flex_none()
        .size(px(ICON_SIZE))
        .text_color(color)
}

/// Renders an icon at `size` px: official full-color brand SVG for Gemini, monochrome SVG mask
/// tinted with `color` otherwise.
pub fn glyph(name: IconName, color: Hsla, size: f32) -> gpui::AnyElement {
    if name == IconName::Gemini {
        return img(GEMINI_LOGO)
            .flex_none()
            .size(px(size))
            .into_any_element();
    }
    icon(name, color).size(px(size)).into_any_element()
}

/// An icon by its asset path (a plugin's SVG), like [`icon`].
pub fn icon_at(path: impl Into<SharedString>, color: Hsla) -> Svg {
    svg()
        .path(path.into())
        .flex_none()
        .size(px(ICON_SIZE))
        .text_color(color)
}

/// A tree's disclosure chevron, `openness` of the way from closed (pointing right, 0) to open
/// (down, 1): in between, it is turning ([`crate::base::motion::Disclosure::chevron`]).
pub fn chevron(openness: f32, color: Hsla) -> Svg {
    if openness <= 0. {
        return icon(IconName::ChevronRight, color);
    }
    if openness >= 1. {
        return icon(IconName::ChevronDown, color);
    }
    icon(IconName::ChevronRight, color).with_transformation(gpui::Transformation::rotate(
        gpui::radians(openness * std::f32::consts::FRAC_PI_2),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_a_valid_svg() {
        for icon in IconName::ALL {
            let source = std::str::from_utf8(icon.source()).unwrap();
            assert!(source.trim_start().starts_with("<svg"), "{icon:?}");
            assert!(source.contains("viewBox=\"0 0 16 16\""), "{icon:?}");
        }
    }
}
