use std::path::Path;

use gpui::prelude::*;
use gpui::{Div, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::picker::FOOTER_HEIGHT;
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;
use crate::search::ui::project_search::{NARROW, ProjectSearch};

impl ProjectSearch {
    /// The keys, and the project searched in.
    pub(in crate::search::ui::project_search) fn render_footer(
        &self,
        width: f32,
        ui: UiColors,
    ) -> Div {
        let root = self
            .root
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned());
        let mut hints = vec![("↑↓", tr("select")), ("↵", tr("open"))];
        if width >= NARROW {
            hints.push(("PgUp PgDn", tr("page")));
            hints.push(("Tab", tr("file mask")));
        }
        hints.push(("esc", tr("close")));
        div()
            .flex_none()
            .h(px(FOOTER_HEIGHT))
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .border_t_1()
            .border_color(ui.divider)
            .child(ui::hint_bar(&hints, ui).flex_none())
            .children(root.map(|root| {
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(tr("in"))
                    .child(icon(IconName::Folder, ui.folder).size(px(13.)))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(ui.text_muted)
                            .child(root),
                    )
            }))
    }
}
