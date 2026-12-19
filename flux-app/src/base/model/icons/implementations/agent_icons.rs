//! The icons of coding agents: their glyphs, brand colors and avatar tiles.

use gpui::prelude::*;
use gpui::{Div, Hsla, Svg, div, img, px};

use crate::base::model::icons::{GEMINI_LOGO, IconName, icon};
use crate::base::theme::UiColors;

/// Maps an [`flux_agent::AgentIcon`] to Flux's monochrome SVG mask glyph.
pub fn agent_icon_name(icon: &flux_agent::AgentIcon) -> IconName {
    match icon {
        flux_agent::AgentIcon::Claude => IconName::Claude,
        flux_agent::AgentIcon::ChatGpt => IconName::ChatGpt,
        flux_agent::AgentIcon::Gemini => IconName::Gemini,
        flux_agent::AgentIcon::Custom(name) => {
            IconName::from_file_name(name).unwrap_or(IconName::Agents)
        }
    }
}

/// Returns an agent's brand color in the active theme.
///
/// ChatGPT's mark is monochrome and follows the theme's text color (light on dark themes, dark on
/// light themes); Claude uses the theme's tuned `ui.claude` token; other agents use their RGB hex
/// `brand_color`.
pub fn agent_brand_color(descriptor: &flux_agent::AgentDescriptor, ui: UiColors) -> Hsla {
    match descriptor.icon {
        flux_agent::AgentIcon::ChatGpt => ui.foreground,
        flux_agent::AgentIcon::Claude => ui.claude,
        _ => gpui::rgb(descriptor.brand_color).into(),
    }
}

/// Renders an agent's SVG glyph in `color` at `size` px.
pub fn agent_icon(descriptor: &flux_agent::AgentDescriptor, color: Hsla, size: f32) -> Svg {
    icon(agent_icon_name(&descriptor.icon), color).size(px(size))
}

/// Renders an agent's SVG glyph in its brand appearance at `size` px.
///
/// Gemini uses the official full-color 2025 brand SVG (`brand/gemini.svg`); ChatGPT uses its
/// monochrome mask in the active theme's text color; other agents use their monochrome mask glyph
/// tinted with [`agent_brand_color`].
pub fn agent_brand_icon(
    descriptor: &flux_agent::AgentDescriptor,
    size: f32,
    ui: UiColors,
) -> gpui::AnyElement {
    if matches!(descriptor.icon, flux_agent::AgentIcon::Gemini) {
        return img(GEMINI_LOGO)
            .flex_none()
            .size(px(size))
            .into_any_element();
    }
    agent_icon(descriptor, agent_brand_color(descriptor, ui), size).into_any_element()
}

/// Renders an agent's tinted icon tile (used in Settings, Welcome cards, and chat avatars).
pub fn agent_avatar_tile(
    descriptor: &flux_agent::AgentDescriptor,
    tile_size: f32,
    glyph_size: f32,
    radius: f32,
    ui: UiColors,
) -> Div {
    let brand = agent_brand_color(descriptor, ui);
    let (bg_alpha, border_alpha) = if matches!(descriptor.icon, flux_agent::AgentIcon::ChatGpt) {
        (0.10, 0.22)
    } else {
        (0.16, 0.32)
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(tile_size))
        .rounded(px(radius))
        .bg(brand.opacity(bg_alpha))
        .border_1()
        .border_color(brand.opacity(border_alpha))
        .child(agent_brand_icon(descriptor, glyph_size, ui))
}
