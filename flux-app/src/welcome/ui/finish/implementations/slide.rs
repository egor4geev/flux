use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{AnyElement, BoxShadow, Context, FontWeight, Window, div, img, point, px};

use crate::base::components::{self as ui, RADIUS_MD};
use crate::base::icons::{self, IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::start_screen::{display_name, shorten_path};
use crate::i18n::{tr, trf};
use crate::project::popup::{branch_label, project_tile};
use crate::search::command_palette;
use crate::welcome::ui::agents::front_workspace;
use crate::welcome::ui::finish::{Project, open_folder, open_project, open_start_window};
use crate::welcome::ui::guide::WelcomeGuide;
use crate::workspace;

const ROW_HEIGHT: f32 = 44.;

const LIST_WIDTH: f32 = 460.;

const PATH_CHARS: usize = 44;

const LOGO_SIZE: f32 = 64.;

pub fn render(
    guide: &mut WelcomeGuide,
    _window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let palette = ui::shortcut_for(&command_palette::Toggle, cx).unwrap_or_default();
    let open_keys = ui::shortcut_for(&workspace::Open, cx);
    let logo = div()
        .relative()
        .size(px(LOGO_SIZE))
        .flex()
        .items_center()
        .justify_center()
        // The glow behind the spark, in the accent.
        .child(
            div()
                .absolute()
                .top(px(LOGO_SIZE * 0.2))
                .left(px(LOGO_SIZE * 0.2))
                .size(px(LOGO_SIZE * 0.6))
                .rounded_full()
                .shadow(vec![BoxShadow {
                    color: UiColors::tint(ui.accent, 0.55),
                    offset: point(px(0.), px(6.)),
                    blur_radius: px(36.),
                    spread_radius: px(6.),
                }]),
        )
        .child(img(icons::LOGO).size(px(LOGO_SIZE)));
    let open_folder = big_button("welcome-open-folder", true, ui)
        .child(icon(IconName::FolderOpen, ui.accent_text).size(px(15.)))
        .child(tr("Open Folder…"))
        .children(open_keys.map(|keys| ui::keys(&keys, ui)))
        .on_click(cx.listener(|_, _, window, cx| open_folder(window, cx)));
    let start_screen = big_button("welcome-start-screen", false, ui)
        .child(tr("Start Screen"))
        .on_click(cx.listener(|guide, _, window, cx| {
            if front_workspace(cx).is_none() {
                open_start_window(cx);
            }
            guide.close(window, cx);
        }));
    let mut rows = Vec::new();
    for (index, project) in guide.finish.projects.clone().into_iter().enumerate() {
        rows.push(project_row(index, project, ui, cx));
    }
    let list = (!rows.is_empty()).then(|| {
        div()
            .mt(px(28.))
            .w(px(LIST_WIDTH))
            .flex()
            .flex_col()
            .child(
                div()
                    .px_2p5()
                    .pb_1p5()
                    .child(ui::section_label(tr("Recent Projects"), ui)),
            )
            .children(rows)
    });
    div()
        .id("welcome-finish")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .items_center()
        .px_10()
        .py_8()
        .child(div().flex_1().min_h(px(0.)))
        .child(logo)
        .child(
            div()
                .mt_4()
                .text_size(px(28.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr("All Set")),
        )
        .child(
            div()
                .mt_2()
                .max_w(px(480.))
                .text_center()
                .text_size(px(14.))
                .line_height(px(21.))
                .text_color(ui.text_muted)
                .child(trf(
                    "Open a project folder — Flux finds its git, languages and agent sessions by itself. The guide is always at hand: Help → Welcome Guide, or {0}.",
                    &[&palette],
                )),
        )
        .child(
            div()
                .mt(px(22.))
                .flex()
                .items_center()
                .gap_2p5()
                .child(open_folder)
                .child(start_screen),
        )
        .children(list)
        .child(div().flex_1().min_h(px(0.)))
        .into_any_element()
}

/// A recent project: its tile, name and path, its branch; a click opens it.
fn project_row(
    index: usize,
    project: Project,
    ui: UiColors,
    cx: &mut Context<WelcomeGuide>,
) -> AnyElement {
    let Project { path, branch } = project;
    div()
        .id(("welcome-recent", index))
        .h(px(ROW_HEIGHT))
        .px_2p5()
        .flex()
        .items_center()
        .gap_3()
        .rounded(px(RADIUS_MD))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .active(move |style| style.bg(ui.pressed))
        .child(project_tile(&path, &ui))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(display_name(&path)),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.dim)
                        .child(shorten_path(&tilde(&path), PATH_CHARS)),
                ),
        )
        .children(branch.map(|branch| branch_label(&branch, ui)))
        .on_click(cx.listener(move |guide, _, window, cx| {
            open_project(path.clone(), cx);
            guide.close(window, cx);
        }))
        .into_any_element()
}

/// A large button of the slide: the accent's tint for the main one (as Flux's main buttons), a
/// bordered one for the other.
fn big_button(id: &'static str, primary: bool, ui: UiColors) -> gpui::Stateful<gpui::Div> {
    let button = div()
        .id(id)
        .h(px(34.))
        .px_4()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(RADIUS_MD))
        .border_1()
        .text_size(px(theme::TEXT_MD + 0.5))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer();
    if primary {
        button
            .border_color(UiColors::tint(ui.accent, 0.55))
            .bg(UiColors::tint(ui.accent, 0.24))
            .text_color(ui.accent_text)
            .hover(move |style| style.bg(UiColors::tint(ui.accent, 0.34)))
            .active(move |style| style.bg(UiColors::tint(ui.accent, 0.42)))
    } else {
        button
            .border_color(ui.input_border)
            .text_color(ui.foreground)
            .hover(move |style| style.bg(ui.hover))
            .active(move |style| style.bg(ui.pressed))
    }
}
