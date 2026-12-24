use gpui::prelude::*;
use gpui::{AnyElement, App, Context, DismissEvent, SharedString, Window, div, px};

use crate::base::icons::{IconName, icon};
use crate::base::picker::{Picker, PickerDelegate};
use crate::base::theme::Theme;
use crate::frame::ui::settings_look::implementations::installed_fonts::{
    code_fonts, interface_fonts,
};
use crate::frame::ui::settings_look::{FontKind, FontList};
use crate::i18n::tr;

impl FontList {
    /// Asks the system for its fonts: made when the list opens, not with the page.
    pub(in crate::frame::ui::settings_look) fn new(kind: FontKind, cx: &App) -> Self {
        let families = match kind {
            FontKind::Interface => interface_fonts(cx),
            FontKind::Code => code_fonts(cx),
        };
        Self {
            kind,
            families,
            found: Vec::new(),
        }
    }

    /// The row of the chosen font; a font that isn't installed has none, and Flux takes its own.
    pub(in crate::frame::ui::settings_look) fn row_of(&self, family: Option<&str>) -> usize {
        self.families
            .iter()
            .position(|known| Some(known.as_ref()) == family)
            .map_or(0, |index| index + 1)
    }
}

/// The rows that answer `query`: every word of it is in the name.
fn answer(families: &[SharedString], own_name: &str, query: &str) -> Vec<Option<SharedString>> {
    let query = query.to_lowercase();
    let fits = |name: &str| {
        let name = name.to_lowercase();
        query.split_whitespace().all(|word| name.contains(word))
    };
    let own = fits(own_name).then_some(None);
    let named = families.iter().filter(|family| fits(family)).cloned();
    own.into_iter().chain(named.map(Some)).collect()
}

impl PickerDelegate for FontList {
    fn placeholder(&self) -> SharedString {
        tr("Search fonts…").into()
    }

    fn match_count(&self) -> usize {
        self.found.len()
    }

    fn update_matches(&mut self, query: &str, _: &mut Window, _: &mut Context<Picker<Self>>) {
        self.found = answer(&self.families, self.kind.own_name(), query);
    }

    fn confirm(&mut self, index: usize, _: &mut Window, cx: &mut Context<Picker<Self>>) {
        if let Some(family) = self.found.get(index).cloned() {
            self.kind.choose(family, cx);
            cx.emit(DismissEvent);
        }
    }

    fn render_match(
        &mut self,
        index: usize,
        _: bool,
        _: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(family) = self.found.get(index) else {
            return div().into_any_element();
        };
        let chosen = self.kind.chosen(cx).as_deref() == family.as_ref().map(AsRef::as_ref);
        // A name in the font itself: the sample.
        let name = match family {
            Some(family) => div().font_family(family.clone()).child(family.clone()),
            None => div().child(self.kind.own_name()),
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .child(name.flex_1().min_w_0().truncate())
            .children(chosen.then(|| icon(IconName::Check, ui.accent_text).size(px(14.))))
            .into_any_element()
    }

    fn empty_message(&self) -> SharedString {
        tr("No such font").into()
    }

    fn width(&self) -> f32 {
        300.
    }

    fn row_height(&self) -> f32 {
        30.
    }

    fn show_footer(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_looks_for_every_word_in_the_name() {
        let families: Vec<SharedString> =
            ["Fira Code", "Fira Sans", "Menlo"].map(Into::into).into();
        let found = |query: &str| -> Vec<String> {
            answer(&families, "Auto", query)
                .into_iter()
                .map(|family| family.map_or("—".to_string(), |family| family.to_string()))
                .collect()
        };
        assert_eq!(found(""), ["—", "Fira Code", "Fira Sans", "Menlo"]);
        assert_eq!(found("co fira"), ["Fira Code"]);
        assert_eq!(found("AUTO"), ["—"]);
        assert!(found("arial").is_empty());
    }

    #[test]
    fn a_font_that_is_gone_is_at_the_row_of_the_own_one() {
        let list = FontList {
            kind: FontKind::Code,
            families: vec!["Fira Code".into(), "Menlo".into()],
            found: Vec::new(),
        };
        assert_eq!(list.row_of(None), 0);
        assert_eq!(list.row_of(Some("Menlo")), 2);
        assert_eq!(list.row_of(Some("Gone")), 0);
    }
}
