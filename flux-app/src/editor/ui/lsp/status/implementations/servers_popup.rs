use gpui::prelude::*;
use gpui::{
    Action, AnyElement, App, ClickEvent, Context, DismissEvent, Div, Entity, EventEmitter,
    FocusHandle, Focusable, FontWeight, Render, Stateful, WeakEntity, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use crate::base::icons::{IconName, file_icon, icon};
use crate::base::motion;
use crate::base::theme::{self, Theme};
use crate::editor::actions::ShowServerLog;
use crate::editor::lsp::LspStore;
use crate::editor::lsp::settings::ConfigureServer;
use crate::editor::ui::lsp::status::{
    ConfigureSelected, Confirm, Dismiss, LogSelected, RowMotion, RowState, SelectNext,
    SelectPrevious, ServerRow, ServersPopup, StopSelected, Tone, key_of, plain_message,
};
use crate::frame::settings_view::{self, Section};
use crate::i18n::tr;
use crate::workspace::Workspace;

pub(in crate::editor::ui::lsp::status) const WIDTH: f32 = 500.;

/// The rows are inset from the popup's edges, as the context menu's items.
const INSET: f32 = 6.;

/// A server: its name over its state.
const ROW_HEIGHT: f32 = 46.;

const ACTION_HEIGHT: f32 = 30.;

const ICON_COLUMN: f32 = 24.;

const FOOTER_HEIGHT: f32 = 34.;

/// Between the status item and the popup above it.
pub(in crate::editor::ui::lsp::status) const ANCHOR_GAP: f32 = 6.;

impl ServersPopup {
    pub(in crate::editor::ui::lsp::status) fn new(
        store: Entity<LspStore>,
        workspace: WeakEntity<Workspace>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let open = store.read(cx).status_ui.popup_open.clone();
        open.set(true);
        let subscriptions = vec![
            // The servers change while it is open: starting, indexing, stopped.
            cx.observe(&store, |_, _, cx| cx.notify()),
            cx.on_release(move |_, _| open.set(false)),
        ];
        Self {
            store,
            workspace,
            selected: 0,
            focus_handle: cx.focus_handle(),
            motion: RowMotion::default(),
            _subscriptions: subscriptions,
        }
    }

    fn rows(&self, cx: &App) -> Vec<ServerRow> {
        self.store.read(cx).overview()
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.rows(cx).len() + 1;
        self.selected = if forward {
            (self.selected + 1) % count
        } else {
            (self.selected + count - 1) % count
        };
        cx.notify();
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.selected != index {
            self.selected = index;
            cx.notify();
        }
    }

    /// ↵: the selected server starts anew; on "Language Server Settings…", Settings open.
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        match rows.get(self.selected) {
            Some(row) if row.state.startable() => {
                let key = row.key.clone();
                self.store
                    .update(cx, |store, cx| store.restart_key(&key, cx));
            }
            Some(_) => {}
            None => self.open_settings(window, cx),
        }
    }

    /// ⌘F2: the selected server stops.
    fn stop_selected(&mut self, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        if let Some(row) = rows.get(self.selected).filter(|row| row.state.stoppable()) {
            let key = row.key.clone();
            self.store.update(cx, |store, cx| store.stop_key(&key, cx));
        }
    }

    /// ⌘, and ⌘L: Configure… and Show Log of the selected server.
    fn act_on_selected(&mut self, log: bool, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        let Some(row) = rows.get(self.selected) else {
            return;
        };
        let action: Box<dyn Action> = if log {
            if !row.has_log {
                return;
            }
            Box::new(ShowServerLog(row.key.clone()))
        } else {
            Box::new(ConfigureServer {
                name: row.key.name.clone(),
            })
        };
        self.close_and(action, window, cx);
    }

    fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        let workspace = self.workspace.clone();
        window.defer(cx, move |window, cx| {
            workspace
                .update(cx, |workspace, cx| {
                    settings_view::open(workspace, Section::LanguageServers, window, cx)
                })
                .ok();
        });
    }

    /// An action of the window for a row (Configure, Show Log): after the popup is gone and focus
    /// is back where it was.
    fn close_and(&mut self, action: Box<dyn Action>, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
    }

    fn render_row(
        &mut self,
        index: usize,
        row: &ServerRow,
        roots: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let selected = self.selected == index;
        let (state, tone) = row.state.describe(row.documents);
        let color = match tone {
            Tone::Quiet => ui.dim,
            Tone::Good => ui.text_muted,
            Tone::Busy => ui.accent_text,
            Tone::Warning => ui.warning,
            Tone::Error => ui.error,
        };
        let glyph = match tone {
            Tone::Warning => Some(icon(IconName::Warning, color).size(px(12.))),
            Tone::Error => Some(icon(IconName::Error, color).size(px(12.))),
            _ => None,
        };
        // The whole story in the tooltip: the server's message, the error it printed.
        let details = match &row.state {
            RowState::Problem(status) => {
                let mut lines = vec![plain_message(status.message.as_deref().unwrap_or(""))];
                lines.extend(row.last_error.clone());
                Some(lines.join("\n"))
            }
            RowState::Failed(reason) | RowState::InstallFailed(reason) => Some(reason.clone()),
            _ => None,
        };
        let file = file_icon(
            &format!("file.{}", row.extension.as_deref().unwrap_or("txt")),
            &ui,
        );
        let mut buttons: Vec<AnyElement> = Vec::new();
        if row.state.startable() {
            let key = row.key.clone();
            let label = if row.state.running() || row.state.stoppable() {
                tr("Restart")
            } else {
                tr("Start Server")
            };
            buttons.push(
                ui::icon_button(("lsp-row-restart", index), IconName::Refresh, ui)
                    .tooltip(ui::tooltip(label, Some("↵".into())))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let key = key.clone();
                        this.store
                            .update(cx, |store, cx| store.restart_key(&key, cx));
                    }))
                    .into_any_element(),
            );
        }
        if row.state.stoppable() {
            let key = row.key.clone();
            buttons.push(
                ui::icon_button(("lsp-row-stop", index), IconName::Stop, ui)
                    .tooltip(ui::tooltip(tr("Stop"), Some("⌘F2".into())))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let key = key.clone();
                        this.store.update(cx, |store, cx| store.stop_key(&key, cx));
                    }))
                    .into_any_element(),
            );
        }
        {
            let name = row.key.name.clone();
            buttons.push(
                ui::icon_button(("lsp-row-configure", index), IconName::Settings, ui)
                    .tooltip(ui::tooltip(
                        tr("Configure…"),
                        Some(
                            crate::base::keymap::shortcut(
                                "lsp_servers_popup::ConfigureSelected",
                                "cmd-,",
                            )
                            .into(),
                        ),
                    ))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        let action = ConfigureServer { name: name.clone() };
                        this.close_and(Box::new(action), window, cx)
                    }))
                    .into_any_element(),
            );
        }
        if row.has_log {
            let key = row.key.clone();
            buttons.push(
                ui::icon_button(("lsp-row-log", index), IconName::Terminal, ui)
                    .tooltip(ui::tooltip(tr("Show Log"), Some("⌘L".into())))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.close_and(Box::new(ShowServerLog(key.clone())), window, cx)
                    }))
                    .into_any_element(),
            );
        }
        let state_line = div()
            .flex()
            .items_center()
            .gap_1()
            .min_w_0()
            .text_size(px(theme::TEXT_SM))
            .text_color(color)
            .children(glyph)
            .child(div().min_w_0().truncate().child(state));
        // Another state (not another percent of the same): it fades in.
        let state_line = self.motion.state(
            &row.key,
            key_of(std::mem::discriminant(&row.state)),
            state_line,
        );
        // What it couldn't load the project over, when it printed that (cargo's error).
        let cause = match &row.state {
            RowState::Problem(_) => row
                .last_error
                .as_deref()
                .and_then(|error| error.lines().next())
                .map(|error| {
                    div()
                        .flex()
                        .min_w_0()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .child(div().flex_1().min_w_0().truncate().child(error.to_string()))
                }),
            _ => None,
        };
        div()
            .id(("lsp-row", index))
            .min_h(px(ROW_HEIGHT))
            .py_1p5()
            .px_2()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .rounded(px(RADIUS_MD))
            .when(selected, |row| row.bg(ui.list_selected))
            .when_some(details, |row, details| {
                row.tooltip(ui::tooltip(details, None))
            })
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.select(index, cx)
                }
            }))
            .child(
                div()
                    .flex_none()
                    .w(px(ICON_COLUMN))
                    .flex()
                    .justify_center()
                    .child(file.render().size(px(16.))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap_2()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_none()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ui.foreground)
                                    .child(row.key.name.clone()),
                            )
                            .when(roots, |line| {
                                line.child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(theme::TEXT_XS))
                                        .text_color(ui.dim)
                                        .child(flux_platform::paths::tilde(&row.key.root)),
                                )
                            }),
                    )
                    .child(state_line)
                    .children(cause),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .children(buttons),
            )
    }

    /// "Language Server Settings…": Settings → Language Servers.
    fn render_settings(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let selected = self.selected == index;
        div()
            .id("lsp-popup-settings")
            .h(px(ACTION_HEIGHT))
            .px_2()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .when(selected, |row| row.bg(ui.list_selected))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.select(index, cx)
                }
            }))
            .on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.open_settings(window, cx)),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(ICON_COLUMN))
                    .flex()
                    .justify_center()
                    .child(icon(IconName::Settings, ui.text_muted).size(px(15.))),
            )
            .child(
                div()
                    .flex_1()
                    .text_color(ui.foreground)
                    .child(tr("Language Server Settings…")),
            )
    }
}

impl EventEmitter<DismissEvent> for ServersPopup {}

impl Focusable for ServersPopup {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ServersPopup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let rows = self.rows(cx);
        self.selected = self.selected.min(rows.len());
        // Servers of several roots (files from several repositories without a project): each
        // shows its root.
        let roots = rows.iter().any(|row| {
            rows.first()
                .is_some_and(|first| first.key.root != row.key.root)
        });
        // A server that comes while the popup is open fades in (`crate::base::motion`).
        self.motion.begin(&rows);
        let items: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let element = self.render_row(index, row, roots, cx);
                if self.motion.came(&row.key) {
                    motion::Appear::fade().apply(("lsp-row-in", key_of(&row.key)), element)
                } else {
                    element.into_any_element()
                }
            })
            .collect();
        let empty = items.is_empty().then(|| {
            div()
                .h(px(ROW_HEIGHT))
                .px_2()
                .flex()
                .items_center()
                .gap_3()
                .text_color(ui.dim)
                .child(
                    div()
                        .flex_none()
                        .w(px(ICON_COLUMN))
                        .flex()
                        .justify_center()
                        .child(icon(IconName::Command, ui.dim).size(px(15.))),
                )
                .child(tr("Language servers start with the files they serve"))
        });
        let settings = self.render_settings(rows.len(), cx);
        crate::base::popup::panel(ui)
            .id("lsp-servers-popup")
            .key_context("LspServersPopup")
            .track_focus(&self.focus_handle)
            .occlude()
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(false, cx)))
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|this, _: &StopSelected, _, cx| this.stop_selected(cx)))
            .on_action(cx.listener(|this, _: &ConfigureSelected, window, cx| {
                this.act_on_selected(false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &LogSelected, window, cx| {
                this.act_on_selected(true, window, cx)
            }))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .child(
                div()
                    .px(px(INSET + 8.))
                    .pt_3()
                    .pb_1p5()
                    .child(ui::section_label(tr("Language Servers"), ui)),
            )
            // Rows that grow, come and go: the list's height glides, the popup's top edge with it.
            .child(motion::glide_height(
                "lsp-servers-list",
                div()
                    .px(px(INSET))
                    .pb(px(INSET))
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .children(items)
                    .children(empty),
            ))
            .child(ui::divider(ui))
            .child(div().p(px(INSET)).child(settings))
            .child(ui::divider(ui))
            .child(
                div()
                    .flex_none()
                    .h(px(FOOTER_HEIGHT))
                    .px(px(INSET + 8.))
                    .flex()
                    .items_center()
                    .child(ui::hint_bar(
                        &[
                            ("↵", tr("restart")),
                            ("⌘F2", tr("stop")),
                            ("⌘L", tr("log")),
                            ("esc", tr("close")),
                        ],
                        ui,
                    )),
            )
    }
}
