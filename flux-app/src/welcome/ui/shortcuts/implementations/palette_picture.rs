use gpui::prelude::*;
use gpui::{Action, App, Div, FontWeight, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::picker::highlighted_text;
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;

/// The palette in the picture under the groups.
const PALETTE_WIDTH: f32 = 540.;

const PALETTE_ROW: f32 = 30.;

/// The palette as a picture: "comm" typed, three commands found — their section, their name with
/// the letters that matched, their keys — the first selected. Drawn as the palette draws itself, so
/// the slide shows where every other key is.
pub(in crate::welcome::ui::shortcuts) fn palette_picture(ui: UiColors, cx: &App) -> Div {
    let query = tr("comm");
    let commands: [(Box<dyn Action>, &str); 3] = [
        (Box::new(crate::git::Commit), "Commit"),
        (
            Box::new(crate::git::commit_panel::CommitAndPush),
            "Commit And Push",
        ),
        (
            Box::new(crate::git::ToggleCommitWindow),
            "Toggle Commit Window",
        ),
    ];
    let rows = commands
        .into_iter()
        .enumerate()
        .map(|(index, (action, title))| {
            let title = tr(title);
            let positions = match_positions(title, query);
            let keys = ui::shortcut_for(action.as_ref(), cx);
            div()
                .h(px(PALETTE_ROW))
                .px(px(10.))
                .flex()
                .items_center()
                .gap_3()
                .rounded(px(ui::RADIUS_MD))
                .when(index == 0, |row| row.bg(ui.list_selected))
                .child(
                    div()
                        .flex_none()
                        .h(px(20.))
                        .px_1p5()
                        .flex()
                        .items_center()
                        .rounded(px(ui::RADIUS_SM))
                        .bg(UiColors::tint(ui.indigo, 0.15))
                        .text_size(px(theme::TEXT_XS))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ui.indigo)
                        .child(tr("Git")),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(highlighted_text(title, &positions, ui.match_text)),
                )
                .children(keys.map(|keys| ui::keys(&keys, ui)))
        });
    let field = div()
        .h(px(34.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(ui::RADIUS_MD))
        .bg(ui.input_background)
        .border_1()
        .border_color(ui.focus_border)
        .child(icon(IconName::Command, ui.text_muted).size(px(14.)))
        .child(query)
        .child(div().ml(px(-6.)).w(px(1.5)).h(px(15.)).bg(ui.accent_text));
    ui::popover(ui)
        .w(px(PALETTE_WIDTH))
        .flex_none()
        .p_2()
        .flex()
        .flex_col()
        .gap_1p5()
        .child(field)
        .child(div().flex().flex_col().gap_0p5().children(rows))
}

/// Where `query` is in `text`, as the palette marks a match: the characters of its first
/// occurrence, case aside (the picture's query is a plain fragment of the names).
fn match_positions(text: &str, query: &str) -> Vec<usize> {
    let lower = |text: &str| -> Vec<char> {
        text.chars()
            .map(|c| c.to_lowercase().next().unwrap_or(c))
            .collect()
    };
    let (text, query) = (lower(text), lower(query));
    if query.is_empty() || query.len() > text.len() {
        return Vec::new();
    }
    (0..=text.len() - query.len())
        .find(|start| text[*start..*start + query.len()] == query[..])
        .map(|start| (start..start + query.len()).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_match_marks_the_fragment_wherever_it_is() {
        assert_eq!(match_positions("Commit", "comm"), vec![0, 1, 2, 3]);
        assert_eq!(
            match_positions("Toggle Commit Window", "comm"),
            vec![7, 8, 9, 10]
        );
        assert_eq!(match_positions("Окно коммита", "комм"), vec![5, 6, 7, 8]);
        assert_eq!(match_positions("Push", "comm"), Vec::<usize>::new());
        assert_eq!(match_positions("Co", "comm"), Vec::<usize>::new());
    }
}
