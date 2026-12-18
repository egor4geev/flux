use gpui::prelude::*;
use gpui::{Div, Hsla, div, img, px, svg};

use crate::base::model::icons::{FileIcon, ICON_SIZE, IconName, IconSource};

impl FileIcon {
    /// One of Flux's icons in `color`.
    pub fn builtin(name: IconName, color: Hsla) -> Self {
        Self {
            source: IconSource::Builtin(name),
            color,
            multicolor: false,
        }
    }

    /// A box of [`ICON_SIZE`] with the icon filling it: `size` and margins of the box apply. A
    /// full-color icon takes the alpha of [`FileIcon::color`] as its opacity: a list mutes an icon
    /// (an excluded file) by tinting its color.
    pub fn render(&self) -> Div {
        let path = self.source.path();
        let inner = if self.multicolor {
            img(path)
                .size_full()
                .opacity(self.color.a)
                .into_any_element()
        } else {
            svg()
                .path(path)
                .size_full()
                .text_color(self.color)
                .into_any_element()
        };
        div().flex_none().size(px(ICON_SIZE)).child(inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::icons::builtin_file_icon;
    use crate::base::theme::Theme;

    #[test]
    fn without_a_set_files_and_folders_are_plain() {
        let ui = Theme::flux_night().ui;
        assert_eq!(
            builtin_file_icon("main.rs", &ui),
            FileIcon::builtin(IconName::File, ui.text_muted)
        );
        assert!(!builtin_file_icon("main.rs", &ui).multicolor);
    }
}
