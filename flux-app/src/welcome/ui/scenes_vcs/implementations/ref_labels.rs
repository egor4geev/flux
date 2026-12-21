use gpui::prelude::*;
use gpui::{Div, FontWeight, Hsla, div, px};

use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;
use crate::welcome::ui::scenes::SCENE_TEXT;

/// A branch's label, as the log draws them: the current branch in the accent, others green.
pub(in crate::welcome::ui::scenes_vcs) fn branch_label(
    name: &str,
    current: bool,
    ui: UiColors,
) -> Div {
    ref_label(
        IconName::Branch,
        name,
        if current { ui.accent } else { ui.green },
        current,
    )
}

/// A tag's label: amber, with the tag's icon.
pub(in crate::welcome::ui::scenes_vcs) fn tag_label(name: &str, ui: UiColors) -> Div {
    ref_label(IconName::Tag, name, ui.amber, false)
}

fn ref_label(glyph: IconName, name: &str, color: Hsla, bold: bool) -> Div {
    div()
        .flex_none()
        .h(px(16.))
        .px(px(5.))
        .flex()
        .items_center()
        .gap(px(3.))
        .rounded(px(4.))
        .bg(UiColors::tint(color, 0.16))
        .text_color(color)
        .text_size(px(SCENE_TEXT - 1.))
        .when(bold, |label| label.font_weight(FontWeight::SEMIBOLD))
        .child(icon(glyph, color).size(px(10.)))
        .child(name.to_string())
}
