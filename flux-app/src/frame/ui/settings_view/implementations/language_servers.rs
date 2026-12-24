//! Settings → Language Servers: the servers, what is done with them, automatic installation.

use flux_lsp::config::ServerConfig;
use flux_lsp::install::Source;
use flux_platform::paths::tilde;
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::prelude::*;
use gpui::{AnyElement, Context, DismissEvent, Div, FontWeight, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, file_icon, icon};
use crate::base::settings;
use crate::base::theme::{self, Theme};
use crate::editor::lsp;
use crate::frame::model::settings_view::{Group, Operation, Section, languages};
use crate::frame::services::settings_view::{check_servers, dirs_label, run_server_job};
use crate::frame::ui::settings_view::{
    Body, Job, Page, PageIcon, SettingsView, section_header, server_rows,
};
use crate::i18n::{tr, trf};

pub(super) fn page() -> Page {
    let body = Body::Drawn(|view, _, _, cx| view.render_language_servers(cx).into_any_element());
    let icon = PageIcon::Named(IconName::Command);
    Page::new(
        Section::LanguageServers,
        Group::Coding,
        tr("Language Servers"),
        icon,
        body,
    )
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

    fn set_auto_install(&mut self, on: bool, cx: &mut Context<Self>) {
        settings::set_auto_install_servers(on, cx);
        if on {
            self.store
                .update(cx, |store, cx| store.retry_not_installed(cx))
                .ok();
        }
        cx.notify();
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

    fn render_server(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let row = &self.servers[index];
        let config = &row.config;
        let languages = languages(&config.extensions, &config.file_names, &row.plugin);
        let file = file_icon(
            &format!("x.{}", config.extensions.first().map_or("", String::as_str)),
            &ui,
        );
        let job = self.jobs.get(&config.name);
        let enabled = row.effective.is_some();
        let own_command = lsp::settings::own_command(&config.name, cx);
        // The user's settings change something (an empty key "Configure…" added doesn't).
        let custom = row
            .effective
            .as_ref()
            .is_some_and(|effective| effective != config);
        let (status, status_color): (String, _) = match (job, &row.source) {
            (None, _) if !enabled => (tr("Turned off: Flux doesn't start it").to_string(), ui.dim),
            (None, Some(Source::Missing)) if own_command.is_some() => (
                trf("Not found: {0}", &[&own_command.unwrap_or_default()]),
                ui.error,
            ),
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
            (Some(Job::Failed(reason)), _) => {
                let first = reason.lines().next().unwrap_or_default();
                (trf("Failed: {0}", &[&first]), ui.error)
            }
            (None, None) => (tr("Checking…").to_string(), ui.dim),
            (None, Some(Source::System(path))) => {
                (trf("On this Mac · {0}", &[&tilde(path)]), ui.text_muted)
            }
            (None, Some(Source::Flux { version })) => (
                match version {
                    Some(version) => trf("Installed by Flux · {0}", &[version]),
                    None => tr("Installed by Flux").to_string(),
                },
                ui.success,
            ),
            (None, Some(Source::Missing)) => match &row.installable {
                Ok(()) => (tr("Not installed").to_string(), ui.dim),
                Err(reason) => (
                    trf("Not installed: {0}", &[&lsp::install_reason(reason)]),
                    ui.dim,
                ),
            },
        };
        let idle = !matches!(job, Some(Job::Working { .. }));
        let buttons: Vec<gpui::AnyElement> = match &row.source {
            _ if !idle => Vec::new(),
            Some(Source::Flux { .. }) => vec![
                ui::text_button(("update", index), tr("Update"), false, ui)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.run(index, Operation::Update, cx)),
                    )
                    .into_any_element(),
                ui::text_button(("delete", index), tr("Delete"), true, ui)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.run(index, Operation::Delete, cx)),
                    )
                    .into_any_element(),
            ],
            Some(Source::Missing) if row.installable.is_ok() && enabled => vec![
                ui::text_button(("install", index), tr("Install"), false, ui)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.run(index, Operation::Install, cx)),
                    )
                    .into_any_element(),
            ],
            _ => Vec::new(),
        };
        // Its key in `settings.json` (part 10.5), and on or off.
        let name = config.name.clone();
        let configure = ui::text_button(("configure", index), tr("Configure…"), false, ui)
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
        let mark = if !enabled {
            Some(ui::badge(tr("Off"), ui.dim))
        } else if custom {
            Some(ui::badge(tr("Custom"), ui.accent_text))
        } else {
            None
        };
        div()
            // The id lets the hover fade.
            .id(("server-row", index))
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .rounded(px(ui::RADIUS_MD))
            .hover(move |style| style.bg(ui.hover))
            .child(file.render().size(px(16.)))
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
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .when(!enabled, |name| name.text_color(ui.text_muted))
                                    .child(config.name.clone()),
                            )
                            .children(mark)
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.dim)
                                    .truncate()
                                    .child(languages),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(status_color)
                            .truncate()
                            .child(status),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .children(buttons)
                    .child(configure)
                    .child(div().w(px(6.)))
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
    fn open_settings_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn render_language_servers(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let auto = settings::auto_install_servers(cx);
        let servers_dir = dirs_label();
        let rows: Vec<AnyElement> = (0..self.servers.len())
            .map(|index| self.render_server(index, cx).into_any_element())
            .collect();
        // No language plugin brings a server: they are in the Marketplace.
        let rows = if rows.is_empty() {
            vec![
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .child(icon(IconName::Puzzle, ui.dim).size(px(16.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("No language servers yet"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr(
                                        "Language plugins bring them: install one for your language in Settings → Plugins.",
                                    )),
                            ),
                    )
                    .child(
                        ui::text_button("open-plugins", tr("Open Plugins"), false, ui).on_click(
                            cx.listener(|this, _, window, cx| {
                                this.select(Section::Plugins, window, cx)
                            }),
                        ),
                    )
                    .into_any_element(),
            ]
        } else {
            rows
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_header(
                tr("Language Servers"),
                tr(
                    "Flux starts the server for the language of an open file: errors, completion, go to definition. Servers installed on this Mac are used as they are; those Flux installed can be updated or deleted here.",
                ),
                ui,
            ))
            .child(
                div()
                    .id("auto-install")
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.set_auto_install(!auto, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("Install missing servers automatically"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr(
                                        "When a file needs a server that isn't on this Mac, Flux downloads it to:",
                                    ))
                                    .child(
                                        div()
                                            .font_family(theme::code_font())
                                            .text_size(px(theme::TEXT_XS))
                                            .child(servers_dir),
                                    ),
                            ),
                    )
                    .child(ui::switch("auto-install-switch", auto, ui)),
            )
            // Part 10.5: what each server is given lives in `settings.json`.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("Server settings"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr(
                                        "Each server's settings, command and environment are in settings.json, under “lsp”: Configure… opens a server's key.",
                                    )),
                            ),
                    )
                    .child(
                        ui::text_button("open-settings-file", tr("Open settings.json"), false, ui)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_settings_file(window, cx)
                            })),
                    ),
            )
            .child(ui::divider(ui))
            .child(div().flex().flex_col().gap_0p5().children(rows))
    }
}
