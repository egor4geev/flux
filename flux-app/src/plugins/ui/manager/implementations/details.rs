use flux_plugin::manifest::Manifest;
use gpui::prelude::*;
use gpui::{Div, div, px};

use crate::base::icons::IconName;
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;
use crate::plugins::model::manager::manifest_lines;
use crate::plugins::ui::manager::permission_row;

/// What a plugin may do beyond the API, in plain words, and what the sandbox keeps from it: the
/// Permissions tab of the Installed and of the Marketplace.
pub(crate) fn permissions_view(manifest: &Manifest, ui: UiColors) -> Div {
    let lines = manifest_lines(manifest, &|text| text.to_string());
    let list = if lines.is_empty() {
        vec![permission_row(
            IconName::CheckCircle,
            ui.success,
            tr("Asks for no special permissions").into(),
            ui.foreground,
            ui,
        )]
    } else {
        lines
            .into_iter()
            .map(|line| {
                let (glyph, text) = if line.broad {
                    (ui.warning, ui.warning)
                } else {
                    (ui.accent_text, ui.foreground)
                };
                permission_row(line.icon, glyph, line.text.into(), text, ui)
            })
            .collect()
    };
    div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().flex().flex_col().gap_1().children(list))
            .child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(tr(
                        "Every plugin may show notifications and questions, and add what its manifest declares. Beyond that, the sandbox lets it reach only its own folder and what is listed here: no other files, no network, no programs.",
                    )),
            )
}
