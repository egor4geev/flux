//! Settings → Language Servers: the servers, what is done with them, automatic installation.

use flux_lsp::config::ServerConfig;
use flux_lsp::install::Source;
use flux_platform::paths::tilde;
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, DismissEvent, Div, Hsla, Stateful, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, file_icon};
use crate::base::params::{Extra, Line, Param, ParamList, Section as Part, card, column, note};
use crate::base::settings;
use crate::base::theme::{self, Theme};
use crate::editor::lsp;
use crate::frame::model::settings_view::{Group, Operation, Section, languages};
use crate::frame::services::settings_view::{check_servers, dirs_label, run_server_job};
use crate::frame::ui::settings_view::{
    Body, Job, Page, PageIcon, ServerRow, SettingsView, server_rows,
};
use crate::i18n::{tr, trf};

pub(super) fn page() -> Page {
    let body = Body::Drawn(|view, _, _, cx| view.render_language_servers(cx));
    let icon = PageIcon::Named(IconName::Command);
    Page::new(
        Section::LanguageServers,
        Group::Coding,
        tr("Language Servers"),
        icon,
        body,
    )
    .lead(tr(
        "Flux starts the server for the language of an open file: errors, completion, go to definition.",
    ))
    .params(|view, _, cx| vec![view.auto_install(cx)])
    .extras(|view, _, _| view.server_extras())
}

/// Where a link leads on the page: to a server by its name.
fn server_place(name: &str) -> String {
    format!("lsp.{name}")
}

impl SettingsView {
    /// Where each server comes from: file checks (and `rustup which`) in the background.
    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        let configs: Vec<ServerConfig> = self
            .servers
            .iter()
            .map(|row| row.effective.clone().unwrap_or_else(|| row.config.clone()))
            .collect();
        let task = cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn(async move { check_servers(&configs) })
                .await;
            this.update(cx, |this, cx| {
                // By name: the rows may have changed meanwhile (a language plugin installed).
                for (name, (source, installable)) in found {
                    if let Some(row) = this.servers.iter_mut().find(|row| row.config.name == name) {
                        row.source = Some(source);
                        row.installable = installable;
                    }
                }
                cx.notify();
            })
            .ok();
        });
        self._tasks.push(task);
    }

    /// The language plugins bring other servers: the rows follow (a row that stays keeps what is
    /// known about it), then where they come from is checked again.
    pub(super) fn servers_changed(&mut self, cx: &mut Context<Self>) {
        self.user_servers = settings::lsp(cx);
        let mut rows = server_rows(&self.plugins, cx);
        for row in &mut rows {
            if let Some(known) = self
                .servers
                .iter()
                .find(|known| known.config == row.config && known.effective == row.effective)
            {
                row.source = known.source.clone();
                row.installable = known.installable.clone();
            }
        }
        self.servers = rows;
        self.refresh(cx);
        cx.notify();
    }

    fn auto_install(&self, cx: &App) -> Param {
        let store = self.store.clone();
        Param::switch(
            "lsp_auto_install",
            tr("Install missing servers automatically"),
            settings::auto_install_servers(cx),
            true,
            move |on, _, cx| {
                settings::set_auto_install_servers(on, cx);
                if on {
                    store
                        .update(cx, |store, cx| store.retry_not_installed(cx))
                        .ok();
                }
            },
        )
        .hint(trf("Flux downloads them to {0}.", &[&dirs_label()]))
        .words(tr("language servers download lsp"))
    }

    fn server_extras(&self) -> Vec<Extra> {
        let extra = |row: &ServerRow| {
            let config = &row.config;
            let files = languages(&config.extensions, &config.file_names, &row.plugin);
            Extra::new(server_place(&config.name), config.name.clone())
                .hint(trf("{0} · language server", &[&files]))
                .words(tr("install update turn off"))
        };
        self.servers.iter().map(extra).collect()
    }

    /// Install, update, or delete in the background; then the window's servers follow.
    fn run(&mut self, index: usize, what: Operation, cx: &mut Context<Self>) {
        let config = self.servers[index].config.clone();
        let name = config.name.clone();
        if matches!(self.jobs.get(&name), Some(Job::Working { .. })) {
            return;
        }
        self.jobs.insert(
            name.clone(),
            Job::Working {
                what,
                progress: None,
            },
        );
        if what == Operation::Delete {
            // Not running from a deleted directory.
            self.store
                .update(cx, |store, cx| store.stop_named(&name, cx))
                .ok();
        }
        let (sender, mut receiver) = mpsc::unbounded();
        let work = cx.background_spawn(async move { run_server_job(config, what, sender) });
        let task = cx.spawn(async move |this, cx| {
            while let Some(mut progress) = receiver.next().await {
                while let Ok(newer) = receiver.try_recv() {
                    progress = newer;
                }
                let shown = this.update(cx, |this, cx| {
                    if let Some(Job::Working {
                        progress: shown, ..
                    }) = this.jobs.get_mut(&name)
                    {
                        *shown = Some(progress);
                        cx.notify();
                    }
                });
                if shown.is_err() {
                    return;
                }
            }
            let result = work.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.jobs.remove(&name);
                        if what != Operation::Delete {
                            this.store
                                .update(cx, |store, cx| store.restart_named(&name, cx))
                                .ok();
                        }
                    }
                    Err(reason) => {
                        this.jobs.insert(name.clone(), Job::Failed(reason));
                    }
                }
                this.refresh(cx);
                cx.notify();
            })
            .ok();
        });
        self._tasks.push(task);
        cx.notify();
    }

    /// What a server is doing or where it comes from, with its color.
    fn server_status(&self, row: &ServerRow, cx: &App) -> (String, Hsla) {
        let ui = Theme::ui(cx);
        match (self.jobs.get(&row.config.name), &row.source) {
            (Some(Job::Working { what, progress }), _) => {
                let mut text = match what {
                    Operation::Install => tr("Installing…").to_string(),
                    Operation::Update => tr("Updating…").to_string(),
                    Operation::Delete => tr("Deleting…").to_string(),
                };
                if let Some(fraction) = progress.as_ref().and_then(|progress| progress.fraction) {
                    text = format!("{text} {}%", (fraction.clamp(0., 1.) * 100.).round() as u32);
                }
                (text, ui.accent_text)
            }
            (None, _) if row.effective.is_none() => (
                tr("Turned off: Flux doesn't start it").to_string(),
                ui.text_muted,
            ),
            (Some(Job::Failed(reason)), _) => {
                let first = reason.lines().next().unwrap_or_default();
                (trf("Failed: {0}", &[&first]), ui.error)
            }
            (None, None) => (tr("Checking…").to_string(), ui.text_muted),
            (None, Some(Source::System(path))) => {
                (trf("On this Mac · {0}", &[&tilde(path)]), ui.success)
            }
            (None, Some(Source::Flux { version })) => (
                match version {
                    Some(version) => trf("Installed by Flux · {0}", &[version]),
                    None => tr("Installed by Flux").to_string(),
                },
                ui.success,
            ),
            (None, Some(Source::Missing)) => {
                if let Some(command) = lsp::settings::own_command(&row.config.name, cx) {
                    return (trf("Not found: {0}", &[&command]), ui.error);
                }
                match &row.installable {
                    Ok(()) => (tr("Not installed").to_string(), ui.text_muted),
                    Err(reason) => (
                        trf("Not installed: {0}", &[&lsp::install_reason(reason)]),
                        ui.warning,
                    ),
                }
            }
        }
    }

    /// What can be done with a server now; nothing while something is being done.
    fn server_buttons(&self, index: usize, cx: &mut Context<Self>) -> Vec<Stateful<Div>> {
        let ui = Theme::ui(cx);
        let row = &self.servers[index];
        let job = self.jobs.get(&row.config.name);
        if matches!(job, Some(Job::Working { .. })) {
            return Vec::new();
        }
        let button = |id: &'static str, label, what, danger, cx: &mut Context<Self>| {
            ui::text_button((id, index), label, danger, ui)
                .on_click(cx.listener(move |this, _, _, cx| this.run(index, what, cx)))
        };
        match &row.source {
            Some(Source::Flux { .. }) => vec![
                button("update", tr("Update"), Operation::Update, false, cx),
                button("delete", tr("Delete"), Operation::Delete, true, cx),
            ],
            Some(Source::Missing) if row.installable.is_ok() && row.effective.is_some() => {
                let label = if matches!(job, Some(Job::Failed(_))) {
                    tr("Retry")
                } else {
                    tr("Install")
                };
                vec![button("install", label, Operation::Install, false, cx)]
            }
            _ => Vec::new(),
        }
    }

    fn server_row(&self, index: usize, cx: &mut Context<Self>) -> Line {
        let ui = Theme::ui(cx);
        let row = &self.servers[index];
        let config = &row.config;
        let enabled = row.effective.is_some();
        // The user's settings change something (an empty key "Configure…" added doesn't).
        let custom = row
            .effective
            .as_ref()
            .is_some_and(|effective| effective != config);
        let mark = if !enabled {
            Some(tr("Off"))
        } else if custom {
            Some(tr("Custom"))
        } else {
            None
        };
        let (status, color) = self.server_status(row, cx);
        let extension = config.extensions.first().map_or("", String::as_str);
        // Its key in `settings.json` (part 10.5), and on or off.
        let name = config.name.clone();
        let configure = ui::icon_button(("configure", index), IconName::Settings, ui)
            .tooltip(ui::tooltip(tr("Configure…"), None))
            .on_click(
                cx.listener(move |this, _, window, cx| this.configure(name.clone(), window, cx)),
            );
        let name = config.name.clone();
        let switch = ui::switch(("server-on", index), enabled, ui)
            .tooltip(ui::tooltip(
                if enabled {
                    tr("Turn off")
                } else {
                    tr("Turn on")
                },
                None,
            ))
            .on_click(
                cx.listener(move |_, _, _, cx| lsp::settings::set_enabled(&name, !enabled, cx)),
            );
        Line::new(config.name.clone())
            .strong()
            .place(server_place(&config.name))
            .icon(
                file_icon(&format!("x.{extension}"), &ui)
                    .render()
                    .size(px(16.)),
            )
            .beside(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(mark.map(|mark| ui::tag(mark, ui)))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_XS))
                            .text_color(ui.text_muted)
                            .child(languages(
                                &config.extensions,
                                &config.file_names,
                                &row.plugin,
                            )),
                    ),
            )
            .hint(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_color(color)
                    .child(div().flex_none().size(px(6.)).rounded(px(3.)).bg(color))
                    .child(div().min_w_0().truncate().child(status)),
            )
            .control(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .children(self.server_buttons(index, cx))
                    .child(configure)
                    .child(switch),
            )
    }

    /// "Configure…" of a server: Settings close, and `settings.json` opens in a tab at its key.
    fn configure(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        cx.emit(DismissEvent);
        window.defer(cx, move |window, cx| {
            workspace.update(cx, |workspace, cx| {
                workspace.configure_lsp_server(&name, window, cx)
            });
        });
    }

    /// "Open settings.json" (Language Servers): Settings close, the file opens in a tab.
    pub(super) fn open_settings_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        cx.emit(DismissEvent);
        window.defer(cx, move |window, cx| {
            workspace.update(cx, |workspace, cx| {
                crate::workspace::Workspace::open_settings_file(workspace, None, window, cx)
            });
        });
    }

    fn render_language_servers(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        // Part 10.5: what each server is given lives in `settings.json`.
        let file = Line::new(tr("Server settings"))
            .hint(tr(
                "The command, the environment and the options of each server are in settings.json, under “lsp”.",
            ))
            .control(
                ui::text_button("open-settings-file", tr("Open settings.json"), false, ui)
                    .on_click(
                        cx.listener(|this, _, window, cx| this.open_settings_file(window, cx)),
                    ),
            );
        let auto = self.auto_install(cx);
        let install = ParamList::new(vec![auto]).after("lsp_auto_install", file);
        // No language plugin brings a server: they are in the Marketplace.
        let servers = if self.servers.is_empty() {
            ui::empty_state(
                IconName::Command,
                tr("No language servers yet"),
                tr("Language plugins bring them. Install one for your language."),
                ui,
            )
            .child(div().pt_2().child(
                ui::text_button("open-plugins", tr("Open Plugins"), false, ui).on_click(
                    cx.listener(|this, _, window, cx| {
                        this.go(
                            Section::Plugins,
                            Some("catalog:languages".into()),
                            window,
                            cx,
                        )
                    }),
                ),
            ))
            .into_any_element()
        } else {
            let rows: Vec<Line> = (0..self.servers.len())
                .map(|index| self.server_row(index, cx))
                .collect();
            Part::new(tr("Servers"))
                .child(card(rows, ui))
                .child(note(
                    tr(
                        "Servers installed on this Mac are used as they are. Those Flux installed can be updated or deleted here.",
                    ),
                    ui,
                ))
                .into_any_element()
        };
        column().child(install).child(servers).into_any_element()
    }
}
