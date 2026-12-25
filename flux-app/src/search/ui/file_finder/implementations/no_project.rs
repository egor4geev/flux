use gpui::prelude::*;
use gpui::{AnyElement, Context, SharedString, Window, div};

use crate::base::keymap;
use crate::base::picker::{Picker, PickerDelegate};
use crate::i18n::{tr, trf};
use crate::search::ui::file_finder::NoProject;

impl PickerDelegate for NoProject {
    fn placeholder(&self) -> SharedString {
        tr("Search files by name…").into()
    }

    fn match_count(&self) -> usize {
        0
    }

    fn update_matches(&mut self, _: &str, _: &mut Window, _: &mut Context<Picker<Self>>) {}

    fn confirm(&mut self, _: usize, _: &mut Window, _: &mut Context<Picker<Self>>) {}

    fn render_match(
        &mut self,
        _: usize,
        _: bool,
        _: &mut Window,
        _: &mut Context<Picker<Self>>,
    ) -> AnyElement {
        div().into_any_element()
    }

    fn empty_message(&self) -> SharedString {
        tr("No project folder").into()
    }

    fn empty_detail(&self) -> SharedString {
        trf(
            "Open a folder with {0} to search across its files.",
            &[&keymap::shortcut("workspace::Open", "cmd-o")],
        )
        .into()
    }
}
