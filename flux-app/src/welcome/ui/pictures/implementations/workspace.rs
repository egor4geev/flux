use gpui::prelude::*;
use gpui::{App, Div, div, px};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::settings::FirstPanel;
use crate::base::theme::{Theme, UiColors};
use crate::i18n::tr;
use crate::welcome::ui::pictures::implementations::parts::{
    agent, code, file, pane, row, side, sign, window,
};

/// The workspace a project opens with: the agents (the console on the left, if it is shown there) or
/// the files.
pub fn workspace(first: FirstPanel, console: bool, compact: bool, height: f32, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let size = if compact { 9. } else { 11. };
    let agents = first == FirstPanel::Agents;
    let tools = match first {
        FirstPanel::Agents => [IconName::Agents, IconName::Project, IconName::FindInFiles],
        FirstPanel::Files => [IconName::Project, IconName::Agents, IconName::FindInFiles],
    };
    let panel = match first {
        FirstPanel::Agents => console.then(|| chats(ui)),
        FirstPanel::Files => Some(files(ui)),
    };
    let middle = if agents {
        chat(ui)
    } else {
        open_file(size, cx)
    };
    window(&tools, 0, ui::RADIUS_MD, ui)
        .h(px(height))
        .text_size(px(size))
        .children(panel)
        .child(middle)
}

fn chats(ui: UiColors) -> Div {
    side(tr("Agents"), ui)
        .child(row(agent(IconName::Claude, ui), tr("Palette"), true, ui))
        .child(row(agent(IconName::ChatGpt, ui), tr("Contrast"), false, ui))
        .child(row(agent(IconName::Gemini, ui), tr("Tests"), false, ui))
}

fn files(ui: UiColors) -> Div {
    side(tr("Project"), ui)
        .child(row(sign(IconName::Folder, ui.text_soft), "src", true, ui))
        .child(row(file("palette.rs", ui), "palette.rs", false, ui))
        .child(row(file("theme.rs", ui), "theme.rs", false, ui))
}

fn chat(ui: UiColors) -> Div {
    let asked = div()
        .flex_none()
        .max_w(gpui::relative(0.86))
        .my(px(6.))
        .px(px(8.))
        .py(px(5.))
        .rounded(px(ui::RADIUS_XS))
        .bg(ui.hover)
        .text_color(ui.foreground)
        .truncate()
        .child(tr("Check the contrast of the text"));
    pane(ui)
        .child(row(
            agent(IconName::Claude, ui),
            tr("A palette for the dark theme"),
            false,
            ui,
        ))
        .child(div().flex_none().flex().justify_end().child(asked))
        .child(row(
            agent(IconName::ChatGpt, ui),
            tr("Checking the palette…"),
            false,
            ui,
        ))
}

fn open_file(size: f32, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    pane(ui)
        .child(row(file("palette.rs", ui), "palette.rs", false, ui))
        .child(code(6, size - 0.5, cx))
}
