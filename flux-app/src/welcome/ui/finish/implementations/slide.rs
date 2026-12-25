use std::path::PathBuf;

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, Stateful, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::start_screen::{display_name, shorten_path};
use crate::i18n::tr;
use crate::project::popup::project_tile;
use crate::welcome::ui::finish::{new_project, open_folder, open_project, start_screen};
use crate::welcome::ui::guide::{BUTTON_HEIGHT, WelcomeGuide, by_tab, centered_heading};

const LIST_WIDTH: f32 = 520.;

const PATH_CHARS: usize = 44;

pub fn render(
    guide: &mut WelcomeGuide,
    window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let projects = guide.finish.projects.clone();
    let rows: Vec<AnyElement> = projects
        .into_iter()
        .enumerate()
        .map(|(index, path)| project_row(index, path, ui, cx))
        .collect();
    let list =
        (!rows.is_empty()).then(|| {
            div()
                .mt(px(16.))
                .w_full()
                .max_w(px(LIST_WIDTH))
                .child(div().min_h(px(28.)).flex().items_center().child(
                    ui::section_label(tr("Recent Projects"), ui).text_size(px(theme::TEXT_SM)),
                ))
                .children(rows)
        });
    div()
        .w_full()
        .pt(px(8.))
        .flex()
        .flex_col()
        .items_center()
        .child(centered_heading(
            tr("All Set"),
            tr(
                "Open a project folder. Flux finds its git, languages and agent sessions by itself. The guide stays in Help → Welcome Guide.",
            ),
            ui,
        ))
        .child(buttons(guide.leads(window), ui, cx))
        .children(list)
        .into_any_element()
}

/// The ways out of the guide; the first is where ↵ leads.
fn buttons(leads: bool, ui: UiColors, cx: &mut Context<WelcomeGuide>) -> Div {
    let glyph = |name, color| icon(name, color).size(px(15.));
    // Its icon stands before the label, which the button brings itself.
    let open = ui::primary_button("welcome-open-folder", "", true, ui)
        .h(px(BUTTON_HEIGHT))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .child(glyph(IconName::FolderOpen, ui.on_accent))
                .child(tr("Open Folder…")),
        )
        .on_click(cx.listener(|_, _: &ClickEvent, window, cx| open_folder(window, cx)));
    let new = ui::text_icon_button(
        "welcome-new-project",
        IconName::FolderPlus,
        tr("Start a New Project"),
        ui,
    )
    .on_click(cx.listener(|guide, _: &ClickEvent, window, cx| new_project(guide, window, cx)));
    let start = ui::text_button("welcome-start-screen", tr("Start Screen"), false, ui)
        .on_click(cx.listener(|guide, _: &ClickEvent, window, cx| start_screen(guide, window, cx)));
    let sized = |button: Stateful<Div>| by_tab(button.h(px(BUTTON_HEIGHT)), ui);
    div()
        .mt(px(18.))
        .flex()
        .flex_wrap()
        .justify_center()
        .gap(px(8.))
        .child(ui::focus_halo(open, "welcome-open-folder-focus", leads, ui))
        .child(sized(new))
        .child(sized(start))
}

/// A recent project: its tile and name, its path at the right; a click opens it.
fn project_row(
    index: usize,
    path: PathBuf,
    ui: UiColors,
    cx: &mut Context<WelcomeGuide>,
) -> AnyElement {
    let row = div()
        .id(("welcome-recent", index))
        .h(px(40.))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(ui::RADIUS_SM))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .active(move |style| style.bg(ui.pressed))
        .child(project_tile(&path, &ui))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(display_name(&path)),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(shorten_path(&tilde(&path), PATH_CHARS)),
        )
        .on_click(cx.listener(move |guide, _: &ClickEvent, window, cx| {
            open_project(path.clone(), cx);
            guide.close(window, cx);
        }));
    by_tab(row, ui).into_any_element()
}
