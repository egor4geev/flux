use std::path::Path;
use std::time::Duration;

use flux_platform::paths::tilde;
use gpui::{Action, App, Context, Div, Entity, SharedString, Window, div, point, prelude::*, px};

use super::{TabItem, Workspace, document_name, status_text};
use crate::base::components::{
    self as ui, GAP, RADIUS_MD, RADIUS_SM, STATUS_BAR_HEIGHT, TITLE_BAR_HEIGHT,
};
use crate::base::context_menu::ContextMenu;
use crate::base::icons::{IconName, file_icon, icon};
use crate::base::keymap::KeyOs;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf, trn};
use crate::terminal::TerminalGroup;
use crate::{
    base::notifications, frame::notifications_panel, frame::title_bar, plugins,
    search::command_palette, search::file_finder, search::project_search,
};

/// In a window narrower than this, the file search bar is not shown in the title bar: it would not
/// fit between the buttons.
const TITLE_SEARCH_MIN_WINDOW: f32 = 920.;

/// The bell when its unread count grows: the count bumps (`crate::base::badge`); the icon swings this
/// many times this far to the sides, dying down.
pub(super) const BELL_SWINGS: f32 = 2.5;
pub(super) const BELL_SWING: f32 = 2.5;
pub(super) const BELL_WOBBLE: crate::base::motion::Curve = crate::base::motion::Curve::eased(
    Duration::from_millis(520),
    crate::base::motion::Easing::Linear,
);

impl Workspace {
    // --- Display ---

    /// The window title "● name — project", derived from the active tab (a terminal tab: "zsh —
    /// project"; without a project: "— Flux"), and a dot on the red button if there are unsaved
    /// changes. We call into the platform only when something has changed.
    pub(super) fn update_title(&mut self, window: &mut Window, cx: &App) {
        let project = self.root.as_deref().and_then(Path::file_name).map_or_else(
            || "Flux".to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let title = match self.active_item() {
            Some(TabItem::Editor(editor)) => {
                let document = editor.read(cx).document();
                let modified = if document.is_modified() { "● " } else { "" };
                format!("{modified}{} — {project}", document_name(document))
            }
            Some(TabItem::Terminal(group)) => format!("{} — {project}", group.read(cx).title(cx)),
            Some(TabItem::Diff(view)) => {
                trf("{0} (diff) — {1}", &[&view.read(cx).title(), &project])
            }
            Some(TabItem::Merge(view)) => {
                trf("{0} (merge) — {1}", &[&view.read(cx).title(), &project])
            }
            Some(TabItem::Log(view)) => format!("{} — {project}", view.read(cx).title()),
            Some(TabItem::Claude(chat)) => {
                format!("{} — {project}", chat.read(cx).session().read(cx).title())
            }
            Some(TabItem::Image(view)) => format!("{} — {project}", view.read(cx).title()),
            Some(TabItem::Plugin(_, view)) => format!("{} — {project}", view.read(cx).title()),
            None => project.clone(),
        };
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        let edited = self.tabs.iter().any(|tab| tab.item.is_modified(cx));
        if edited != self.edited {
            window.set_window_edited(edited);
            self.edited = edited;
        }
    }

    /// The title bar on the window frame: space for the traffic lights, the project and branch, the
    /// file search bar in the middle, buttons on the right. A double-click acts like one on a macOS
    /// window title bar. On Windows (part 10.9, `crate::frame::title_bar`) it is the window's caption: the
    /// menu button at the left, the window buttons at the right end.
    pub(super) fn render_title_bar(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let os = title_bar::os();
        let fullscreen = window.is_fullscreen();
        let leading = title_bar::leading(os, fullscreen);
        // The project and ▾: a click shows the recent projects (part 10.4).
        let project = title_bar::clickable_any(os, crate::project::popup::project_chip(self, cx));
        let branch = crate::git::branches_popup::branch_chip(self, cx)
            .map(|branch| title_bar::clickable_any(os, branch));
        let search = Self::render_title_search(os, ui, window, cx);
        let button =
            |id: &'static str, name: IconName, label: &'static str, action: Box<dyn Action>| {
                let keys = ui::shortcut_for(action.as_ref(), cx);
                title_bar::clickable(
                    os,
                    ui::icon_button(id, name, ui)
                        .tooltip(ui::tooltip(label, keys))
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(action.boxed_clone(), cx)
                        }),
                )
            };
        // Windows: the menu bar's menus behind a button where the traffic lights are on macOS.
        let menu = (os == KeyOs::Windows).then(|| {
            title_bar::clickable(
                os,
                ui::icon_button("title-menu", IconName::Menu, ui)
                    .tooltip(ui::tooltip(tr("Main Menu"), None))
                    .on_click(cx.listener(|this, _, window, cx| this.open_main_menu(window, cx))),
            )
        });
        let window_buttons = title_bar::render_window_buttons(
            title_bar::window_buttons(os, fullscreen, true, window.is_maximized()),
            ui,
        );
        let bar = div()
            .id("title-bar")
            .relative()
            .flex_none()
            .h(px(TITLE_BAR_HEIGHT))
            .pl(px(leading))
            .pr(px(title_bar::trailing(os, fullscreen)))
            .flex()
            .items_center()
            .gap_2()
            .when(title_bar::handles_double_click(os), |bar| {
                bar.on_click(|event, window, _| {
                    if event.click_count() == 2 {
                        window.titlebar_double_click();
                    }
                })
            });
        title_bar::caption(os, bar)
            .children(search)
            .children(menu)
            .child(project)
            .children(branch)
            .child(div().flex_1())
            .child(button(
                "title-find-in-files",
                IconName::FindInFiles,
                tr("Find in Files"),
                project_search::Toggle.boxed_clone(),
            ))
            .child(button(
                "title-commands",
                IconName::Command,
                tr("Command Palette"),
                command_palette::Toggle.boxed_clone(),
            ))
            .children(window_buttons)
    }

    /// The file search bar in the middle of the title bar; a narrow window has no room for it.
    fn render_title_search(
        os: KeyOs,
        ui: UiColors,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<Div> {
        (f32::from(window.viewport_size().width) >= TITLE_SEARCH_MIN_WINDOW).then(|| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(title_bar::clickable(
                    os,
                    div()
                        .id("title-search")
                        .w(px(340.))
                        .h(px(26.))
                        .px_2()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(RADIUS_MD))
                        .bg(ui.input_background)
                        .border_1()
                        .border_color(ui.input_border)
                        .cursor_pointer()
                        .text_color(ui.dim)
                        .hover(move |style| {
                            style
                                .border_color(ui.elevated_border)
                                .text_color(ui.text_muted)
                        })
                        .active(crate::base::motion::press)
                        .on_click(|_, window, cx| {
                            window.dispatch_action(file_finder::Toggle.boxed_clone(), cx)
                        })
                        .child(icon(IconName::Search, ui.dim).size(px(13.)))
                        .child(div().flex_1().child(tr("Search files")))
                        .children(
                            ui::shortcut_for(&file_finder::Toggle, cx)
                                .map(|keys| ui::keys(&keys, ui)),
                        ),
                ))
        })
    }

    /// The title bar's menu button on Windows (part 10.9): the menu bar's menus in Flux's own
    /// popup (`crate::app::menu::popup`), right under the button.
    pub(super) fn open_main_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let os = title_bar::os();
        let menu = cx.new(|cx| crate::app::menu::popup(ContextMenu::new(window, cx), os));
        let position = point(
            px(title_bar::leading(os, window.is_fullscreen())),
            px(TITLE_BAR_HEIGHT - 4.),
        );
        self.show_menu(menu, position, window, cx);
    }

    /// Status bar on the window frame: message on the left; position, cursors, language, and line
    /// endings on the right. Status bar on the window frame: on the left, a message or the path of
    /// the active file; on the right, the position, cursors, language as a colored badge (the file
    /// type color), and line endings.
    /// The bell at the right end of the status bar: the unread count (red with unread errors); a
    /// click shows or hides the Notifications window.
    pub(super) fn render_bell(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let center = self.notification_center.read(cx);
        let unread = center.unread_count();
        // The count grew: the badge bumps and the bell wobbles once (`crate::base::badge`).
        let mut bell = self.bell.get();
        let grew = bell.track(unread, BELL_WOBBLE);
        self.bell.set(bell);
        let bump = crate::base::badge::progress(grew, window);
        let wobble = grew.map_or(1., |since| {
            crate::base::motion::animate(since, BELL_WOBBLE, window)
        });
        // Swings to the sides, dying down.
        let swing =
            BELL_SWING * (wobble * BELL_SWINGS * std::f32::consts::TAU).sin() * (1. - wobble);
        let color = if center.unread_kind() == Some(notifications::NotificationKind::Error) {
            ui.error
        } else {
            ui.accent_text
        };
        let open = self.journal_open;
        div().flex_none().pr(px(GAP + 2.)).child(
            div()
                .id("status-bell")
                .h(px(20.))
                .px_1()
                .flex()
                .items_center()
                .gap_1()
                .rounded(px(RADIUS_SM))
                .cursor_pointer()
                .when(open, |bell| bell.bg(ui.accent_soft))
                .when(!open, |bell| bell.hover(move |style| style.bg(ui.hover)))
                .tooltip(ui::tooltip(tr("Notifications"), None))
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(notifications_panel::Toggle), cx)
                })
                .child(
                    div()
                        .when(swing != 0., |icon| {
                            icon.transform_translate(px(swing), px(0.))
                        })
                        .child(
                            icon(
                                IconName::Bell,
                                if open {
                                    ui.accent_text
                                } else if unread > 0 {
                                    color
                                } else {
                                    ui.text_muted
                                },
                            )
                            .size(px(13.)),
                        ),
                )
                .when(unread > 0, |bell| {
                    bell.child(
                        div()
                            .text_size(px(theme::TEXT_XS))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(color)
                            .map(|badge| crate::base::badge::bump_style(badge, bump))
                            .child(if unread > 99 {
                                "99+".to_string()
                            } else {
                                unread.to_string()
                            }),
                    )
                }),
        )
    }

    pub(super) fn render_status_bar(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        // The country check's flag, at the end of every kind of bar (part «Флаг страны»).
        let region = crate::agents::region_status::status_item;
        let bar = div()
            .flex_none()
            .h(px(STATUS_BAR_HEIGHT))
            .px(px(GAP + 6.))
            .flex()
            .items_center()
            .gap_3()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted);
        let editor = match self.active_item() {
            Some(TabItem::Editor(editor)) => editor,
            Some(TabItem::Terminal(group)) => return self.terminal_status(bar, &group, cx),
            Some(TabItem::Diff(view)) => match view.read(cx).working_copy().cloned() {
                Some(editor) => editor,
                None => {
                    let path = self.display_path(view.read(cx).path());
                    let text = div().flex_1().min_w_0().truncate().child(path.clone());
                    return bar.child(status_text(&path, text)).children(region(cx));
                }
            },
            Some(TabItem::Log(_) | TabItem::Claude(_) | TabItem::Plugin(..)) => {
                let left: SharedString = self.status_message.clone().unwrap_or_default();
                return bar
                    .child(status_text(
                        &left,
                        div().flex_1().min_w_0().truncate().child(left.clone()),
                    ))
                    .children(crate::git::status_item(self.git.read(cx), ui))
                    .children(region(cx));
            }
            Some(TabItem::Merge(view)) => {
                let path = self.display_path(view.read(cx).path());
                let left: SharedString = match &self.status_message {
                    Some(message) => message.clone(),
                    None => path.into(),
                };
                return bar
                    .child(status_text(
                        &left,
                        div().flex_1().min_w_0().truncate().child(left.clone()),
                    ))
                    .children(crate::git::status_item(self.git.read(cx), ui))
                    .children(region(cx));
            }
            // A picture: its file's path (a chat's picture — its name).
            Some(TabItem::Image(view)) => {
                let left: SharedString = match (&self.status_message, view.read(cx).path()) {
                    (Some(message), _) => message.clone(),
                    (None, Some(path)) => self.display_path(path).into(),
                    (None, None) => view.read(cx).title(),
                };
                return bar
                    .child(status_text(
                        &left,
                        div().flex_1().min_w_0().truncate().child(left.clone()),
                    ))
                    .children(crate::git::status_item(self.git.read(cx), ui))
                    .children(region(cx));
            }
            None => {
                let text = match &self.root {
                    Some(root) => tilde(root),
                    None => trf(
                        "No project — open a folder with {0}",
                        &[&crate::base::keymap::shortcut("workspace::Open", "cmd-o")],
                    ),
                };
                return bar
                    .child(status_text(
                        &text,
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(ui.dim)
                            .child(text.clone()),
                    ))
                    .children(region(cx));
            }
        };
        let editor_id = editor.entity_id();
        let editor = editor.read(cx);
        let status = editor.status_info();
        let path = editor.document().path();
        let file = file_icon(&editor.document().display_name(), &ui);
        let (key, left): (SharedString, _) = match status.message {
            Some(message) => (
                message.clone(),
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .min_w_0()
                    .text_color(ui.foreground)
                    .child(icon(IconName::Info, ui.info).size(px(13.)))
                    .child(div().truncate().child(message)),
            ),
            None => {
                let path: SharedString = match path {
                    Some(path) => self.display_path(path).into(),
                    None => tr("Untitled").into(),
                };
                (
                    path.clone(),
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .min_w_0()
                        .child(file.render().size(px(13.)))
                        .child(div().truncate().child(path)),
                )
            }
        };
        let item = |text: String| div().flex_none().whitespace_nowrap().child(text);
        bar.child(status_text(
            &key,
            div().flex_1().min_w_0().flex().child(left),
        ))
        .child(item(trf(
            "Ln {0}, Col {1}",
            &[&status.line, &status.column],
        )))
        .when(status.cursors > 1, |bar| {
            bar.child(ui::badge(
                trn(status.cursors, "{n} cursor", "{n} cursors"),
                ui.accent_text,
            ))
        })
        .child(
            div()
                .flex_none()
                .h(px(20.))
                .px_2()
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(px(10.))
                .bg(UiColors::tint(file.color, 0.12))
                .text_color(file.color)
                .child(div().size(px(6.)).rounded(px(3.)).bg(file.color))
                .child(item(status.language)),
        )
        .children(crate::editor::diagnostics::status_item(editor, ui))
        .children(crate::git::status_item(self.git.read(cx), ui))
        .children(crate::editor::lsp::status_item(
            self.lsp.read(cx),
            Some(editor_id),
            ui,
        ))
        .child(item(status.line_ending.to_string()).text_color(ui.dim))
        .children(region(cx))
    }

    /// The status bar under a terminal tab: a message for a few seconds, otherwise the active
    /// terminal's process and directory.
    fn terminal_status(
        &self,
        bar: gpui::Div,
        group: &Entity<TerminalGroup>,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let ui = Theme::ui(cx);
        let region = crate::agents::region_status::status_item;
        if let Some(message) = &self.status_message {
            return bar
                .child(status_text(
                    message,
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .min_w_0()
                        .text_color(ui.foreground)
                        .child(icon(IconName::Info, ui.info).size(px(13.)))
                        .child(div().truncate().child(message.clone())),
                ))
                .children(region(cx));
        }
        let view = group.read(cx).active_view();
        let view = view.read(cx);
        let directory = view.displayed_cwd().map(tilde);
        // A terminal's process and directory change as it works: they fade in only with the tab.
        bar.child(status_text(
            &format!("terminal-{}", group.entity_id()),
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap_1p5()
                .child(icon(IconName::Terminal, ui.green).size(px(13.)))
                .child(
                    div()
                        .flex_none()
                        .text_color(ui.foreground)
                        .child(view.label()),
                )
                .children(directory.map(|directory| div().truncate().child(directory))),
        ))
        .children(region(cx))
    }

    /// Display path: relative to the project root, or with `~` outside it.
    fn display_path(&self, path: &Path) -> String {
        match self
            .root
            .as_deref()
            .and_then(|root| path.strip_prefix(root).ok())
        {
            Some(relative) => relative.display().to_string(),
            None => tilde(path),
        }
    }

    /// The bottom of the window: the status bar, then the plugins' items, Claude, what plays, the
    /// memory, an update and the bell.
    pub(super) fn render_status_row(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .child(div().flex_1().min_w_0().child(self.render_status_bar(cx)))
            // The plugins' items stay whatever the tab (part 10.3): the active task, the
            // next meeting.
            .children(plugins::status_bar_items(self, cx))
            // They fade in as they come (`crate::base::motion`).
            .children(self.render_claude_status(cx).map(|status| {
                crate::base::motion::Appear::fade()
                    .apply("claude-status", div().flex_none().child(status))
            }))
            // A voice message playing anywhere in Flux (FluxGram part 4): who, ⏸.
            .children(crate::media::now_playing::status_item(cx))
            // Flux's memory, when Settings → Memory turns it on (release 0.9.0).
            .children(crate::app::memory_status::status_item(cx))
            // An update of Flux on its way (part 10.8): the download, a restart to finish.
            .children(crate::app::updates::status_item(cx).map(|update| {
                crate::base::motion::Appear::fade()
                    .apply("update-status", div().flex_none().child(update))
            }))
            .child(self.render_bell(window, cx))
    }
}
