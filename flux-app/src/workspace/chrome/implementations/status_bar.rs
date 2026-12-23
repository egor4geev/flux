//! The status bar: what is open and what is wrong with it at the left, the state of Flux at the right.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, Focusable, MouseButton, MouseDownEvent, SharedString,
    Stateful, Window, div, point, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, file_icon, icon};
use crate::base::settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::editor::Editor;
use crate::frame::launchpad::{ChoiceMenu, ChoiceRow, close_open, corner_at};
use crate::i18n::{tr, trf, trn};
use crate::plugins;
use crate::workspace::chrome::{LEFT, RIGHT, has_room, status_item};
use crate::workspace::{TabItem, Workspace, status_text};

/// `item` as a macOS pop-up button: `open` runs on the press. A press while its popup is open only
/// closes it (the popup's own "click outside"): the capture phase sees it before it goes.
pub(in crate::workspace::chrome) fn opens_popup(
    item: Stateful<Div>,
    is_open: impl Fn(&Workspace) -> bool + 'static,
    open: impl Fn(&mut Workspace, &MouseDownEvent, &mut Window, &mut Context<Workspace>) + 'static,
    cx: &Context<Workspace>,
) -> Stateful<Div> {
    let was_open = Rc::new(Cell::new(false));
    item.capture_any_mouse_down({
        let was_open = was_open.clone();
        cx.listener(move |workspace, _, _, _| was_open.set(is_open(workspace)))
    })
    .on_mouse_down(
        MouseButton::Left,
        cx.listener(move |workspace, event, window, cx| {
            cx.stop_propagation();
            if !was_open.get() {
                open(workspace, event, window, cx)
            }
        }),
    )
}

/// The menu of the status bar: a switch per item. It stays while the user turns them.
fn open_status_menu(
    workspace: &mut Workspace,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    // The window under it must not take the keyboard from the menu.
    cx.stop_propagation();
    close_open(workspace, window, cx);
    workspace.toggle_modal(window, cx, |_, cx| {
        ChoiceMenu::new(tr("Status Bar Items"), status_rows, cx)
    });
    let bar = px(ui::metrics(cx).status_bar);
    let at = point(event.position.x, window.viewport_size().height - bar);
    workspace.anchor_modal_at(at, corner_at(at, window));
}

fn status_rows(cx: &App) -> Vec<ChoiceRow> {
    LEFT.iter()
        .chain(&RIGHT)
        .chain(&["notifications"])
        .map(|id| {
            let shown = settings::status_shown(id, cx);
            ChoiceRow {
                checked: Some(shown),
                stays: true,
                ..ChoiceRow::new(
                    item_name(id),
                    Rc::new(move |_: &mut Window, cx: &mut App| {
                        settings::set_status_shown(id, !shown, cx)
                    }),
                )
            }
        })
        .collect()
}

fn item_name(id: &str) -> &'static str {
    match id {
        "branch" => tr("Git Branch"),
        "problems" => tr("Problems"),
        "server" => tr("Language Server"),
        "region" => tr("Region Check"),
        "agents" => tr("Agent at Work"),
        "limits" => tr("Subscription Limits"),
        "plugins" => tr("Plugins' Items"),
        "memory" => tr("Memory"),
        "position" => tr("Cursor Position"),
        "indent" => tr("Indents"),
        "encoding" => tr("Encoding"),
        "line_ending" => tr("Line Endings"),
        "language" => tr("File Language"),
        _ => tr("Notifications"),
    }
}

impl Workspace {
    /// The bottom of the window. The items are the user's to choose (the right button, "…"); what
    /// happens now — an operation of Git, a voice message, an update — shows by itself.
    pub(in crate::workspace) fn render_status_row(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let width = f32::from(window.viewport_size().width);
        let shown = |id: &str, cx: &App| has_room(id, width) && settings::status_shown(id, cx);
        let editor = self.status_editor(cx);
        let left: Vec<AnyElement> = LEFT
            .into_iter()
            .filter(|id| shown(id, cx))
            .filter_map(|id| self.render_item(id, editor.as_ref(), cx))
            .collect();
        let right: Vec<AnyElement> = RIGHT
            .into_iter()
            .filter(|id| shown(id, cx))
            .filter_map(|id| self.render_item(id, editor.as_ref(), cx))
            .collect();
        let bell =
            settings::status_shown("notifications", cx).then(|| self.render_bell(window, cx));
        let more = opens_popup(
            status_item("status-more", ui),
            |workspace| workspace.modal_is::<ChoiceMenu>(),
            open_status_menu,
            cx,
        )
        .tooltip(ui::tooltip(tr("Customize the Status Bar"), None))
        .child(icon(IconName::More, ui.text_muted).size(px(13.)));
        div()
            .id("status-bar")
            .flex_none()
            .h(px(ui::metrics(cx).status_bar))
            .px_2()
            .flex()
            .items_center()
            .gap(px(2.))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .on_mouse_down(MouseButton::Right, cx.listener(open_status_menu))
            // A press here leaves the focus where it was.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .children(left)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px_1p5()
                    .child(self.render_what_is_open(editor.as_ref(), ui, cx)),
            )
            .children(crate::git::status_item(self.git.read(cx), ui))
            // A voice message playing anywhere in Flux (FluxGram part 4): who, ⏸.
            .children(crate::media::now_playing::status_item(cx))
            .children(right)
            // An update of Flux on its way (part 10.8): the download, a restart to finish.
            .children(crate::app::updates::status_item(cx).map(|update| {
                crate::base::motion::Appear::fade()
                    .apply("update-status", div().flex_none().child(update))
            }))
            .children(bell)
            .child(more)
    }

    /// The editor whose state the bar shows: the active tab's, a diff's own text.
    fn status_editor(&self, cx: &App) -> Option<Entity<Editor>> {
        match self.active_item()? {
            TabItem::Editor(editor) => Some(editor),
            TabItem::Diff(view) => view.read(cx).working_copy().cloned(),
            _ => None,
        }
    }

    /// One of the items; `None` — it has nothing to say now.
    fn render_item(
        &self,
        id: &str,
        editor: Option<&Entity<Editor>>,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let ui = Theme::ui(cx);
        match id {
            "branch" => {
                let active = self.active_path(cx);
                let label = self.git.read(cx).branch_label(active.as_deref())?;
                Some(
                    status_item("status-branch", ui)
                        .tooltip(ui::tooltip(
                            tr("Branches"),
                            ui::shortcut_for(&crate::git::Branches, cx),
                        ))
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(crate::git::Branches), cx)
                        })
                        .child(icon(IconName::Branch, ui.text_muted).size(px(13.)))
                        .child(div().max_w(px(200.)).truncate().child(label))
                        .into_any_element(),
                )
            }
            "region" => self.render_region_status(cx),
            "agents" => self.agents_item(cx),
            "limits" => self.limits_item(cx),
            "plugins" => plugins::status_bar_items(self.plugins.read(cx), cx),
            "memory" => crate::app::memory_status::status_item(cx),
            _ => {
                let editor = editor?;
                let item = self.render_editor_item(id, editor, ui, cx)?;
                if !matches!(id, "problems" | "position") {
                    return Some(item);
                }
                // What these do, they do in the document: it has the focus before the click.
                let document = editor.focus_handle(cx);
                Some(
                    div()
                        .flex_none()
                        .capture_any_mouse_down(move |_, window, _| window.focus(&document))
                        .child(item)
                        .into_any_element(),
                )
            }
        }
    }

    /// An item about the open document.
    fn render_editor_item(
        &self,
        id: &str,
        editor: &Entity<Editor>,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let editor_id = editor.entity_id();
        let editor = editor.read(cx);
        let text = |text: SharedString| {
            div()
                .flex_none()
                .px_1p5()
                .whitespace_nowrap()
                .child(text)
                .into_any_element()
        };
        match id {
            "problems" => crate::editor::diagnostics::status_item(editor, ui)
                .map(IntoElement::into_any_element),
            "server" => crate::editor::lsp::status_item(self.lsp.read(cx), Some(editor_id), ui)
                .map(|server| div().flex_none().px_1p5().child(server).into_any_element()),
            "position" => {
                let status = editor.status_info();
                Some(
                    status_item("status-position", ui)
                        .tooltip(ui::tooltip(
                            tr("Go to Line"),
                            ui::shortcut_for(&crate::editor::go_to_line::Toggle, cx),
                        ))
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(crate::editor::go_to_line::Toggle), cx)
                        })
                        .child(trf("Ln {0}, Col {1}", &[&status.line, &status.column]))
                        .when(status.cursors > 1, |item| {
                            item.child(ui::badge(
                                trn(status.cursors, "{n} cursor", "{n} cursors"),
                                ui.accent_text,
                            ))
                        })
                        .into_any_element(),
                )
            }
            "indent" => Some(text(match editor.status_info().indent {
                Some(spaces) => trf("Spaces: {0}", &[&spaces]).into(),
                None => tr("Indented with Tabs").into(),
            })),
            // Every document is read and written as UTF-8.
            "encoding" => Some(text("UTF-8".into())),
            "line_ending" => Some(text(editor.status_info().line_ending.into())),
            "language" => Some(text(editor.status_info().language.into())),
            _ => None,
        }
    }

    /// What the bar says of what is open: a message for a while, else its path; it fades in as it
    /// changes.
    fn render_what_is_open(
        &self,
        editor: Option<&Entity<Editor>>,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> AnyElement {
        let editor_message = editor.and_then(|editor| editor.read(cx).status_info().message);
        if let Some(message) = editor_message.or_else(|| self.status_message.clone()) {
            return status_text(
                &message,
                line()
                    .text_color(ui.foreground)
                    .child(icon(IconName::Info, ui.info).size(px(13.)))
                    .child(div().truncate().child(message.clone())),
            );
        }
        let path = match (self.active_item(), editor) {
            (_, Some(editor)) => {
                let document = editor.read(cx).document();
                let path = match document.path() {
                    Some(path) => self.display_path(path),
                    None => tr("Untitled").to_string(),
                };
                let file = file_icon(&document.display_name(), &ui);
                return status_text(
                    &path,
                    line()
                        .child(file.render().size(px(13.)))
                        .child(div().truncate().child(path.clone())),
                );
            }
            (Some(TabItem::Terminal(group)), _) => {
                let view = group.read(cx).active_view();
                let view = view.read(cx);
                // A terminal's process and directory change as it works: they fade in only with
                // the tab.
                return status_text(
                    &format!("terminal-{}", group.entity_id()),
                    line()
                        .child(icon(IconName::Terminal, ui.green).size(px(13.)))
                        .child(
                            div()
                                .flex_none()
                                .text_color(ui.foreground)
                                .child(view.label()),
                        )
                        .children(
                            view.displayed_cwd()
                                .map(|directory| div().truncate().child(tilde(directory))),
                        ),
                );
            }
            (Some(TabItem::Diff(view)), _) => self.display_path(view.read(cx).path()),
            (Some(TabItem::Merge(view)), _) => self.display_path(view.read(cx).path()),
            // A picture: its file's path (a chat's picture — its name).
            (Some(TabItem::Image(view)), _) => {
                let view = view.read(cx);
                view.path()
                    .map_or_else(|| view.title().to_string(), |path| self.display_path(path))
            }
            (Some(_), _) => String::new(),
            (None, _) => match &self.root {
                Some(root) => tilde(root),
                None => trf(
                    "No project — open a folder with {0}",
                    &[&crate::base::keymap::shortcut("workspace::Open", "cmd-o")],
                ),
            },
        };
        status_text(&path, line().child(div().truncate().child(path.clone())))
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
}

fn line() -> Div {
    div().flex().items_center().gap_1p5().min_w_0()
}
