use gpui::prelude::*;
use gpui::{App, Div, FontWeight, div, px};

use crate::base::components as ui;
use crate::base::icons::{self, IconName, icon};
use crate::base::theme::{Theme, UiColors};
use crate::i18n::tr;
use crate::welcome::ui::scenes::{self, SCENE_TEXT, opaque};
use crate::welcome::ui::scenes_vcs::{Change, branch_label, flat};

/// The commit window's island, open: wide enough for a file, its folder and its counts.
pub(in crate::welcome::ui::scenes_vcs) const COMMIT_WIDTH: f32 = 214.;

/// The commit window's rows of changes.
const CHANGE_ROW: f32 = 22.;

const CHANGES: [Change; 3] = [
    Change {
        name: "color.rs",
        folder: "src",
        added: 12,
        deleted: 3,
        checked: true,
    },
    Change {
        name: "lib.rs",
        folder: "src",
        added: 1,
        deleted: 0,
        checked: true,
    },
    Change {
        name: "README.md",
        folder: "",
        added: 4,
        deleted: 1,
        checked: false,
    },
];

/// The commit window: its header with the branch, the changes, the message as it is typed (`typed`
/// of it), Commit (pressed by `pressed`) and, once `committed`, only the file left out.
pub(crate) fn commit_window(typed: f32, pressed: f32, committed: f32, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let done = committed > 0.5;
    let message = tr("Short #rgb form in from_hex");
    let shown_chars = (message.chars().count() as f32 * typed).round() as usize;
    let text: String = if done {
        String::new()
    } else {
        message.chars().take(shown_chars).collect()
    };
    let typing = typed > 0. && !done;
    let changes: Vec<&Change> = CHANGES
        .iter()
        .filter(|change| !(done && change.checked))
        .collect();
    let header = div()
        .h(px(26.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(8.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon(IconName::Commit, ui.text_muted).size(px(13.)))
        .child(tr("Commit"))
        .child(div().flex_1())
        .child(branch_label("main", true, ui));
    let section = div()
        .px(px(10.))
        .pt(px(4.))
        .pb(px(2.))
        .child(ui::section_label(
            format!("{} · {}", tr("Changes"), changes.len()),
            ui,
        ));
    let rows = changes.into_iter().map(|change| change_row(change, ui));
    let field = div()
        .mx(px(8.))
        .h(px(54.))
        .flex_none()
        .px(px(8.))
        .py(px(6.))
        .rounded(px(6.))
        .bg(opaque(ui.input_background))
        .border_1()
        .border_color(if typing {
            ui.focus_border
        } else {
            ui.input_border
        })
        .when(text.is_empty(), |field| {
            field.text_color(ui.dim).child(tr("Commit Message"))
        })
        .when(!text.is_empty(), |field| {
            field.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .child(text.clone())
                    .when(typing, |line| {
                        line.child(div().ml(px(1.)).w(px(1.5)).h(px(13.)).bg(ui.accent_text))
                    }),
            )
        });
    // The footer as the commit window has it: Amend, then Commit (pressed by `pressed`) and Commit
    // and Push….
    let press = if done { 0. } else { pressed };
    let amend = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(8.))
        .pt(px(8.))
        .text_color(ui.text_muted)
        .child(
            div()
                .size(px(12.))
                .rounded(px(3.))
                .border_1()
                .border_color(ui.text_muted),
        )
        .child(tr("Amend"));
    let commit_button = div()
        .h(px(24.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(UiColors::tint(ui.accent, 0.55))
        .bg(UiColors::tint(ui.accent, 0.24 + 0.2 * press))
        .text_color(ui.accent_text)
        .font_weight(FontWeight::MEDIUM)
        .child(tr("Commit"));
    let push_button = div()
        .h(px(24.))
        .px(px(9.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(ui.input_border)
        .child(tr("Commit and Push…"));
    let content = div()
        .w(px(COMMIT_WIDTH))
        .h_full()
        .flex()
        .flex_col()
        .child(header)
        .child(section)
        .children(rows)
        .child(div().flex_1())
        .child(field)
        .child(amend)
        .child(
            div()
                .flex()
                .gap(px(8.))
                .px(px(8.))
                .pt(px(8.))
                .pb(px(8.))
                .whitespace_nowrap()
                .child(commit_button)
                .child(push_button),
        );
    scenes::island(cx)
        .flex_none()
        .h_full()
        .when(flat(cx), |island| {
            island.border_r_1().border_color(ui.island_border)
        })
        .child(content)
}

/// A row of the commit window's changes: the box, the file's icon and name in its version control
/// color, the folder, the counts.
fn change_row(change: &Change, ui: UiColors) -> Div {
    let checkbox = div()
        .size(px(12.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .when(change.checked, |box_| {
            box_.bg(ui.accent)
                .child(icon(IconName::Check, ui.on_accent).size(px(9.)))
        })
        .when(!change.checked, |box_| {
            box_.border_1().border_color(ui.text_muted)
        });
    div()
        .h(px(CHANGE_ROW))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .whitespace_nowrap()
        .child(checkbox)
        .child(icons::file_icon(change.name, &ui).render().size(px(12.)))
        .child(div().text_color(ui.vcs_modified).child(change.name))
        .child(div().text_color(ui.dim).child(change.folder))
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .gap(px(4.))
                .text_size(px(SCENE_TEXT - 0.5))
                .child(
                    div()
                        .text_color(ui.diff_added)
                        .child(format!("+{}", change.added)),
                )
                .when(change.deleted > 0, |counts| {
                    counts.child(
                        div()
                            .text_color(ui.error)
                            .child(format!("−{}", change.deleted)),
                    )
                }),
        )
}
