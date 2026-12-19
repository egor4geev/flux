//! What a tab shows: its face as a ghost when it closes, the directory name that tells tabs
//! apart.

use std::path::Path;

use gpui::prelude::*;
use gpui::{FontWeight, SharedString, div, px};

use crate::base::icons::{IconName, icon};
use crate::base::tab_strip::{self, shorten};
use crate::base::theme::UiColors;
use crate::terminal::ui::panel::TAB_LABEL_MAX_CHARS;

/// How a tab looks as a ghost when it closes (`crate::base::tab_strip::Face`): its icon and labels, in
/// the place of the tab's own.
pub(in crate::terminal::ui::panel) fn tab_face(
    title: &SharedString,
    detail: &Option<String>,
    active: bool,
    ui: UiColors,
) -> tab_strip::Face {
    let title = shorten(title, TAB_LABEL_MAX_CHARS);
    let detail = detail
        .as_deref()
        .map(|detail| shorten(detail, TAB_LABEL_MAX_CHARS));
    std::rc::Rc::new(move || {
        div()
            .size_full()
            .pl_2()
            .pr_1()
            .flex()
            .items_center()
            .gap_1p5()
            .border_1()
            .border_color(gpui::transparent_black())
            .text_color(if active { ui.foreground } else { ui.text_muted })
            .when(active, |face| face.font_weight(FontWeight::MEDIUM))
            .child(icon(IconName::Terminal, ui.green).size(px(13.)))
            .child(div().whitespace_nowrap().child(title.clone()))
            .children(
                detail
                    .clone()
                    .map(|detail| div().whitespace_nowrap().text_color(ui.dim).child(detail)),
            )
            .into_any_element()
    })
}

/// The last component of a directory, for telling tabs apart.
pub(in crate::terminal::ui::panel) fn directory_name(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_name_is_the_last_component() {
        assert_eq!(
            directory_name(Path::new("/Users/me/dev/flux")).as_deref(),
            Some("flux")
        );
        assert_eq!(directory_name(Path::new("/")), None);
    }
}
