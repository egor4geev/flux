use gpui::prelude::*;
use gpui::{Context, IntoElement, actions, div, px};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::settings::UiStyle;
use crate::base::theme::Theme;
use crate::frame::ui::launchpad::{BUTTON_SIZE, Tool, plugin_tool_button, tool_button};
use crate::i18n::tr;
use crate::workspace::Workspace;

actions!(
    launchpad,
    [
        /// The Claude icon: shows the console, or hides it when shown, whatever has the focus
        /// (⌘Esc, `claude::ToggleClaude`, goes by the focus). Not in the command palette.
        ToggleClaude,
        /// The Commit icon toggles the visible panel regardless of focus.
        ToggleCommit,
        /// The Terminal icon toggles the visible panel regardless of focus.
        ToggleTerminal,
    ]
);

/// Width of the strip; the buttons are centered.
pub const WIDTH: f32 = 40.;

/// Flat: the space between the line under the title bar and the first button.
const FLAT_TOP_INSET: f32 = 4.;

/// The tool strip: one button per tool; the open one gets an accent background and a marker on the
/// left.
pub fn render(workspace: &Workspace, cx: &Context<Workspace>) -> impl IntoElement + use<> {
    let ui = Theme::ui(cx);
    // Flat (part 10.4): a line divides the strip from the panels, and the first button keeps away
    // from the line under the title bar.
    let flat = ui::style(cx) == UiStyle::Flat;
    div()
        .flex_none()
        .w(px(WIDTH))
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .gap_1p5()
        .pb(px(ui::GAP))
        .when(flat, |strip| {
            strip
                .pt(px(FLAT_TOP_INSET))
                .border_r_1()
                .border_color(ui.island_border)
        })
        .children(
            Tool::ALL
                .into_iter()
                .filter(|tool| workspace.tool_visible(*tool, cx))
                .map(|tool| tool_button(workspace, tool, cx)),
        )
        .children(
            workspace
                .plugins
                .read(cx)
                .tool_windows()
                .iter()
                .filter(|tool| tool.on_left())
                .map(|tool| plugin_tool_button(workspace, tool, cx))
                .collect::<Vec<_>>(),
        )
        // Settings: at the bottom of the strip, apart from the tools; above them, the windows of the
        // right island: the plugins', then Notifications. A plugin's window among the editor's tabs
        // has no icon here: it opens from the palette, its keys, the plugin; nor have its dialog and
        // the blocks of its Settings page (API 0.5).
        .child(div().flex_1())
        .children(
            workspace
                .plugins
                .read(cx)
                .tool_windows()
                .iter()
                .filter(|tool| tool.on_right())
                .map(|tool| plugin_tool_button(workspace, tool, cx))
                .collect::<Vec<_>>(),
        )
        .children(
            Tool::BOTTOM
                .into_iter()
                .filter(|tool| workspace.tool_visible(*tool, cx))
                .map(|tool| tool_button(workspace, tool, cx)),
        )
        .child({
            let open = crate::frame::settings_view::is_open(workspace);
            let keys = ui::shortcut_for(&crate::frame::settings_view::Toggle, cx);
            ui::toggle_button("settings", IconName::Settings, open, ui)
                .size(px(BUTTON_SIZE))
                .rounded(px(ui::RADIUS_MD))
                .tooltip(ui::tooltip(tr("Settings"), keys))
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(crate::frame::settings_view::Toggle), cx)
                })
        })
}
