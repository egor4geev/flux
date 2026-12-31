//! The title bar: the mark, the project and its branch, the file search, the buttons.

use flux_run::RunState;
use gpui::prelude::*;
use gpui::{Action, AnyElement, App, Context, Stateful, Window, div, point, px};

use crate::base::components::{self as ui, RADIUS_SM, TITLE_BAR_HEIGHT};
use crate::base::context_menu::ContextMenu;
use crate::base::icons::{IconName, icon};
use crate::base::keymap::KeyOs;
use crate::base::motion;
use crate::base::settings;
use crate::base::theme::{self, Appearance, Theme, UiColors};
use crate::frame::launchpad::{self, ToggleSidebar};
use crate::frame::settings_view;
use crate::frame::title_bar::{self, HeaderFit};
use crate::i18n::tr;
use crate::run::CapsuleDebug;
use crate::search::{command_palette, file_finder, project_search};
use crate::workspace::{ShowHome, ShowMainMenu, ToggleAppearance, Workspace};

/// A button of the bar with the gap after it.
const TITLE_BUTTON: f32 = 36.;

impl Workspace {
    /// The title bar on the window frame. A double-click acts like one on a macOS window title bar.
    /// On Windows (part 10.9, `crate::frame::title_bar`) it is the window's caption: the menu button
    /// at the left, the window buttons at the right end.
    pub(in crate::workspace) fn render_title_bar(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let os = title_bar::os();
        let fullscreen = window.is_fullscreen();
        let menu = (os == KeyOs::Windows).then(|| {
            title_bar::clickable(
                os,
                ui::icon_button("title-menu", IconName::Menu, ui)
                    .tooltip(ui::tooltip(
                        tr("Main Menu"),
                        ui::shortcut_for(&ShowMainMenu, cx),
                    ))
                    .on_click(cx.listener(|this, _, window, cx| this.open_main_menu(window, cx))),
            )
        });
        let menu_shown = menu.is_some();
        let window_buttons = title_bar::window_buttons(os, fullscreen, true, window.is_maximized());
        let window_buttons_width = window_buttons.len() as f32 * title_bar::WINDOW_BUTTON_WIDTH;
        let window_buttons = title_bar::render_window_buttons(window_buttons, ui);
        let bar = div()
            .id("title-bar")
            .relative()
            .flex_none()
            .h(px(TITLE_BAR_HEIGHT))
            .pl(px(title_bar::leading(os, fullscreen)))
            .pr(px(title_bar::trailing(os, fullscreen)))
            .flex()
            .items_center()
            .gap_1p5()
            .text_color(ui.foreground)
            .when(title_bar::handles_double_click(os), |bar| {
                bar.on_click(|event, window, _| {
                    if event.click_count() == 2 {
                        window.titlebar_double_click();
                    }
                })
            });
        let bar = title_bar::caption(os, bar).children(menu);
        let button = |shown| if shown { TITLE_BUTTON } else { 0. };
        let taken = title_bar::leading(os, fullscreen)
            + title_bar::trailing(os, fullscreen)
            + window_buttons_width
            + button(menu_shown)
            + button(launchpad::all_hidden(self, cx));
        let run_extra = self.root.is_some().then(|| self.capsule_extra(cx));
        let fit = HeaderFit::with_run(window.viewport_size().width.into(), taken, run_extra);
        self.project_header(bar, fit, os, ui, cx)
            .children(window_buttons)
    }

    /// What the capsule has beyond a name and ▶.
    fn capsule_extra(&self, cx: &App) -> f32 {
        let run = match &self.run.toolbar.state {
            RunState::Building => HeaderFit::RUN_EXTRA_BUILDING,
            RunState::Running => HeaderFit::RUN_EXTRA_RUNNING,
            RunState::Exited { code } if *code != Some(0) => HeaderFit::RUN_EXTRA_ERROR,
            RunState::Failed { .. } => HeaderFit::RUN_EXTRA_ERROR,
            RunState::Idle | RunState::Exited { .. } => HeaderFit::RUN_EXTRA_IDLE,
        };
        let going = matches!(
            self.run.toolbar.state,
            RunState::Building | RunState::Running
        );
        match self.capsule_debug(cx) {
            CapsuleDebug::Going(here) if here.stands => HeaderFit::RUN_EXTRA_PAUSED,
            CapsuleDebug::Going(_) => HeaderFit::RUN_EXTRA_DEBUGGED,
            CapsuleDebug::Ready if !going => run + HeaderFit::RUN_EXTRA_BUG,
            CapsuleDebug::Ready | CapsuleDebug::Absent => run,
        }
    }

    /// Over a project: where we are, what to find, what to turn on and off.
    fn project_header(
        &self,
        bar: Stateful<gpui::Div>,
        fit: HeaderFit,
        os: KeyOs,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Stateful<gpui::Div> {
        let mark = home_button(tr("Start Page"), os, ui, cx);
        let project = crate::project::popup::project_chip(self, fit.project, cx);
        let branch = fit
            .show_branch
            .then(|| self.render_branch_chip(fit.branch, cx))
            .flatten();
        let search = match fit.search {
            Some(width) => search_field(width, fit.keys, os, ui, cx),
            None => action_button(
                "title-search",
                IconName::Search,
                tr("Search files"),
                &file_finder::Toggle,
                os,
                ui,
                cx,
            ),
        };
        let run_capsule = self
            .render_run_capsule(fit.run_name_max, cx)
            .map(|capsule| title_bar::clickable_any(os, capsule));
        bar.child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .gap_1p5()
                .child(mark)
                .child(title_bar::clickable_any(os, project))
                .children(branch.map(|branch| title_bar::clickable_any(os, branch))),
        )
        .child(search)
        .children(run_capsule)
        .child(
            div()
                // The field is in the middle while the names at its left leave it there.
                .when(fit.centered, |right| right.flex_1())
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(action_button(
                    "title-find-in-files",
                    IconName::FindInFiles,
                    tr("Find in Files"),
                    &project_search::Toggle,
                    os,
                    ui,
                    cx,
                ))
                .child(action_button(
                    "title-commands",
                    IconName::Command,
                    tr("Command Palette"),
                    &command_palette::Toggle,
                    os,
                    ui,
                    cx,
                ))
                .when(settings::panels(cx).title_button, |right| {
                    right.child(action_button(
                        "title-sidebar",
                        IconName::Sidebar,
                        if self.left_tool().is_some() {
                            tr("Hide the Side Panel")
                        } else {
                            tr("Show the Side Panel")
                        },
                        &ToggleSidebar,
                        os,
                        ui,
                        cx,
                    ))
                })
                // Every button is off the strips: "…" is still there.
                .when(launchpad::all_hidden(self, cx), |right| {
                    right.child(title_bar::clickable(os, launchpad::more_button(cx)))
                })
                .child(appearance_button(os, ui, cx))
                .child(settings_button(self, os, ui, cx)),
        )
    }

    /// The title bar's menu button on Windows (part 10.9): the menu bar's menus in Flux's own
    /// popup (`crate::app::menu::popup`), right under the button.
    pub(in crate::workspace) fn open_main_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let os = title_bar::os();
        let menu = cx.new(|cx| crate::app::menu::popup(ContextMenu::new(window, cx), os));
        let position = point(
            px(title_bar::leading(os, window.is_fullscreen())),
            px(TITLE_BAR_HEIGHT - 4.),
        );
        self.show_menu(menu, position, window, cx);
    }
}

/// The mark of Flux: the start page, and back from it.
fn home_button(
    tooltip: &'static str,
    os: KeyOs,
    ui: UiColors,
    cx: &Context<Workspace>,
) -> AnyElement {
    let button = div()
        .id("title-home")
        .flex_none()
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_SM))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .active(motion::press)
        .tooltip(ui::tooltip(tooltip, ui::shortcut_for(&ShowHome, cx)))
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowHome), cx))
        .child(icon(IconName::Logo, ui.accent).size(px(18.)));
    title_bar::clickable(os, button).into_any_element()
}

fn appearance_button(os: KeyOs, ui: UiColors, cx: &Context<Workspace>) -> AnyElement {
    let (glyph, label) = match Theme::get(cx).appearance {
        Appearance::Light => (IconName::Moon, tr("Dark Theme")),
        Appearance::Dark => (IconName::Sun, tr("Light Theme")),
    };
    action_button(
        "title-appearance",
        glyph,
        label,
        &ToggleAppearance,
        os,
        ui,
        cx,
    )
}

fn settings_button(
    workspace: &Workspace,
    os: KeyOs,
    ui: UiColors,
    cx: &Context<Workspace>,
) -> AnyElement {
    let open = settings_view::is_open(workspace);
    let button = ui::toggle_button("title-settings", IconName::Settings, open, ui)
        .tooltip(ui::tooltip(
            tr("Settings"),
            ui::shortcut_for(&settings_view::Toggle, cx),
        ))
        .on_click(|_, window, cx| window.dispatch_action(Box::new(settings_view::Toggle), cx));
    title_bar::clickable(os, button).into_any_element()
}

/// A button of the title bar: the action's icon, its name and keys in the tooltip.
fn action_button(
    id: &'static str,
    glyph: IconName,
    label: &'static str,
    action: &dyn Action,
    os: KeyOs,
    ui: UiColors,
    cx: &Context<Workspace>,
) -> AnyElement {
    let keys = ui::shortcut_for(action, cx);
    let action = action.boxed_clone();
    let button = ui::icon_button(id, glyph, ui)
        .tooltip(ui::tooltip(label, keys))
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx));
    title_bar::clickable(os, button).into_any_element()
}

/// The file search as a field: a click opens the search over the window.
fn search_field(
    width: f32,
    keys: bool,
    os: KeyOs,
    ui: UiColors,
    cx: &Context<Workspace>,
) -> AnyElement {
    let field = div()
        .id("title-search")
        .flex_none()
        .w(px(width))
        .h(px(30.))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(RADIUS_SM))
        .bg(ui.hover)
        .border_1()
        .border_color(ui.island_border)
        .cursor_pointer()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .hover(move |style| {
            style
                .border_color(ui.elevated_border)
                .text_color(ui.foreground)
        })
        .active(motion::press)
        .tooltip(ui::tooltip(
            tr("Search files"),
            ui::shortcut_for(&file_finder::Toggle, cx),
        ))
        .on_click(|_, window, cx| window.dispatch_action(file_finder::Toggle.boxed_clone(), cx))
        .child(icon(IconName::Search, ui.text_muted).size(px(14.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(tr("Search files")),
        )
        .when(keys, |field| {
            field.children(
                ui::shortcut_for(&file_finder::Toggle, cx).map(|keys| ui::keys(&keys, ui)),
            )
        });
    title_bar::clickable(os, field).into_any_element()
}
