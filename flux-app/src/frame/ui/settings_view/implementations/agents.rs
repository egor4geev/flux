//! Settings → Agents: the overview, the choices the agents share.

use gpui::prelude::*;
use gpui::{App, Context, Div, FontWeight, SharedString, div, px};

use crate::agents::{self, CliState, region_status};
use crate::base::components as ui;
use crate::base::icons::{self, IconName, icon};
use crate::base::region_guard;
use crate::base::settings;
use crate::base::theme::{self, Theme};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon, SettingsView, section_header};
use crate::i18n::{tr, trf};

pub(super) fn page() -> Page {
    let body = Body::Drawn(|view, _, _, cx| view.render_claude(cx).into_any_element());
    let icon = PageIcon::Named(IconName::Agents);
    Page::new(Section::Agents, Group::Agents, tr("All Agents"), icon, body)
        // The fields belong to no agent now: what is typed in them is saved nowhere.
        .opened(|view, _, _, _| view.selected_agent = None)
}

/// A page per agent Flux knows.
pub(super) fn agent_pages(cx: &App) -> Vec<Page> {
    let body = Body::Drawn(|view, section, _, cx| match section {
        Section::Agent(id) => view.render_agent_detail(id, cx).into_any_element(),
        _ => div().into_any_element(),
    });
    crate::base::agent_registry::all_factories(cx)
        .iter()
        .map(|factory| {
            let agent = factory.descriptor().clone();
            let section = Section::Agent(agent.id.as_str().to_string().into());
            let name = agent.name.clone();
            let icon = PageIcon::Agent(Box::new(agent));
            Page::new(section, Group::Agents, name, icon, body).opened(|view, section, _, cx| {
                if let Section::Agent(id) = section {
                    view.open_agent_detail(id, cx);
                }
            })
        })
        .collect()
}

impl SettingsView {
    /// Claude Code: on or off, the CLI, the defaults of new sessions, the chat's switches, more
    /// Drills into Settings → Agents → `<Agent>` and syncs the text inputs to that agent's config.
    fn open_agent_detail(&mut self, agent_id: &str, cx: &mut Context<Self>) {
        let cfg = settings::agent_config(agent_id, cx);
        let args = cfg.extra_args.join(" ");
        let countries = cfg.blocked_countries.join(", ");
        let proxy = match &cfg.proxy {
            flux_agent::ProxyConfig::Custom(url) => url.clone(),
            _ => String::new(),
        };
        // The previous agent's address typed just now is saved first, not dropped.
        if self.proxy_commit.take().is_some() {
            self.commit_agent_proxy(cx);
        }
        // Set `selected_agent` to `None` while populating fields so InputEvent subscribers don't
        // overwrite the previous agent's config during sync.
        self.selected_agent = None;
        self.claude_args
            .update(cx, |input, cx| input.set_text(&args, cx));
        self.countries
            .update(cx, |input, cx| input.set_text(&countries, cx));
        self.agent_proxy
            .update(cx, |input, cx| input.set_text(&proxy, cx));
        self.selected_agent = Some(agent_id.to_string());
        cx.notify();
    }

    /// Saves the typed proxy address of the selected agent once it is an address
    /// ([`settings::proxy_url_valid`]); until then the agent keeps the proxy it had.
    pub(super) fn commit_agent_proxy(&mut self, cx: &mut Context<Self>) {
        self.proxy_commit = None;
        let Some(agent_id) = self.selected_agent.clone() else {
            return;
        };
        let url = self.agent_proxy.read(cx).text().trim().to_string();
        if !settings::proxy_url_valid(&url) {
            return;
        }
        let proxy = flux_agent::ProxyConfig::Custom(url);
        if settings::agent_config(&agent_id, cx).proxy != proxy {
            settings::update_agent_config(&agent_id, cx, |cfg| cfg.proxy = proxy);
        }
    }

    /// Settings → Agents: overview of connected agents + shared settings (`03`), or drill-down
    /// page for a single agent with breadcrumbs (`03b`).
    pub(super) fn render_claude(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let agents_cfg = settings::agents(cx);
        let factories = crate::base::agent_registry::all_factories(cx);
        let enabled_factories = crate::base::agent_registry::enabled_factories(cx);
        let default_factory = crate::base::agent_registry::default_factory(cx);
        let default_id = default_factory.descriptor().id.as_str().to_string();
        let default_name = default_factory.descriptor().name.clone();
        let store = self.claude.read(cx);

        let card = |label: SharedString| {
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .p_1()
                .rounded(px(ui::RADIUS_MD))
                .border_1()
                .border_color(ui.island_border)
                .child(
                    div()
                        .px_3()
                        .pt_2()
                        .pb_1()
                        .child(ui::section_label(label, ui)),
                )
        };

        let shared_switch = |id: &'static str,
                             title: &'static str,
                             detail: &'static str,
                             on: bool,
                             change: fn(&mut settings::AgentsSettings, bool),
                             cx: &mut Context<Self>| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .rounded(px(ui::RADIUS_MD))
                .cursor_pointer()
                .hover(move |style| style.bg(ui.hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    settings::update_agents(cx, |a| change(a, !on));
                    this.claude.update(cx, |_, cx| cx.notify());
                    cx.notify();
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(title)
                        .child(
                            div()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(ui.dim)
                                .child(detail),
                        ),
                )
                .child(ui::switch(
                    SharedString::from(format!("{id}-switch")),
                    on,
                    ui,
                ))
        };

        // Default agent picker row (segmented pills of enabled agents).
        let default_picker = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .p_0p5()
            .rounded(px(ui::RADIUS_MD))
            .bg(ui.input_background)
            .border_1()
            .border_color(ui.input_border)
            .children(enabled_factories.iter().map(|f| {
                let desc = f.descriptor();
                let id = desc.id.as_str().to_string();
                let chosen = id == default_id;
                div()
                    .id(SharedString::from(format!("default-agent-{id}")))
                    .h(px(26.))
                    .px(px(9.))
                    .rounded(px(ui::RADIUS_SM))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_size(px(theme::TEXT_SM))
                    .when(chosen, |p| {
                        p.bg(ui.list_selected)
                            .text_color(ui.foreground)
                            .font_weight(FontWeight::MEDIUM)
                    })
                    .when(!chosen, |p| {
                        p.text_color(ui.text_muted).hover(move |s| s.bg(ui.hover))
                    })
                    .child(crate::base::icons::agent_brand_icon(desc, 12., ui))
                    .child(desc.name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let id = id.clone();
                        settings::update_agents(cx, |a| a.default = Some(id));
                        this.claude
                            .update(cx, |store, cx| store.refresh_default_factory(cx));
                        cx.notify();
                    }))
            }));

        let default_row = div()
            .px_3()
            .py_2()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .min_w(px(180.))
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(tr("Default agent"))
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .child(if enabled_factories.is_empty() {
                                tr("No agent enabled — buttons show “Connect an agent…”")
                                    .to_string()
                            } else {
                                trf(
                                    "On buttons: “Explain with {0}”, “Reply with {0}”",
                                    &[&default_name],
                                )
                            }),
                    ),
            )
            .when(!enabled_factories.is_empty(), |row| {
                row.child(default_picker)
            });

        let mut connected_card = card(tr("Connected Agents").into()).child(default_row);

        for factory in &factories {
            let desc = factory.descriptor().clone();
            let id = desc.id.as_str().to_string();
            let cfg = crate::base::agent_registry::agent_settings(&id, cx);
            let runtime = store.agent_state(&id);
            let is_default = id == default_id && cfg.enabled;
            let verdict = region_guard::verdict_for(&id, cx);

            // Build concise metadata line: version · tier · account · model · 5h limit.
            let mut meta: Vec<String> = Vec::new();
            match runtime.map(|r| &r.cli) {
                Some(CliState::Ready {
                    version, account, ..
                }) => {
                    meta.push(version.clone());
                    if let Some(tier) = runtime.and_then(|r| r.tier.as_ref()) {
                        meta.push(tier.clone());
                    }
                    if let Some(acct) = account {
                        meta.push(acct.clone());
                    }
                }
                Some(CliState::SignedOut { version, .. }) => {
                    if let Some(v) = version {
                        meta.push(v.clone());
                    }
                    meta.push(tr("Sign in required").to_string());
                }
                Some(CliState::Missing) => meta.push(tr("Not installed").to_string()),
                Some(CliState::Failed(_)) => meta.push(tr("Doesn't respond").to_string()),
                Some(CliState::NoGitBash) => meta.push(tr("Needs Git for Windows").to_string()),
                Some(CliState::Checking) | None => meta.push(tr("Checking…").to_string()),
            }
            if let Some(model_id) = &cfg.model {
                let model_name = runtime
                    .and_then(|r| {
                        r.models
                            .iter()
                            .find(|m| {
                                m.id == *model_id
                                    || m.resolved.as_deref() == Some(model_id.as_str())
                            })
                            .map(|m| m.display_name.clone())
                    })
                    .unwrap_or_else(|| crate::agents::composer::model_label(model_id));
                // Without an effort here, sessions think at the default one: shown as well.
                let effort_id = cfg.effort.as_deref().unwrap_or(agents::DEFAULT_EFFORT);
                let efforts_list = runtime.map(|r| r.efforts.as_slice()).unwrap_or(&[]);
                let effort_name = crate::agents::composer::effort_short(effort_id, efforts_list);
                meta.push(format!("{model_name} ({effort_name})"));
            }
            if let Some(w) = agents::limits_for(&id, cx).and_then(|l| l.five_hour) {
                meta.push(format!("{} {}%", tr("5h"), agents::percent(w.utilization)));
            }

            let id_for_open = id.clone();
            let id_for_toggle = id.clone();
            let enabled_now = cfg.enabled;

            connected_card = connected_card.child(ui::divider(ui).mx_3()).child(
                div()
                    .id(SharedString::from(format!("settings-agent-row-{id}")))
                    .px_3()
                    .py(px(10.))
                    .rounded(px(ui::RADIUS_MD))
                    .cursor_pointer()
                    .hover(move |s| s.bg(ui.hover))
                    .flex()
                    .items_center()
                    .gap_3()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select(Section::Agent(id_for_open.clone().into()), window, cx);
                    }))
                    .child(icons::agent_avatar_tile(&desc, 34., 16., 8., ui))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(ui.foreground)
                                            .child(desc.full_name.clone()),
                                    )
                                    .when(is_default, |r| {
                                        r.child(
                                            div()
                                                .px(px(6.))
                                                .py(px(1.))
                                                .rounded(px(ui::RADIUS_SM))
                                                .bg(ui.accent_soft)
                                                .text_size(px(theme::TEXT_XS))
                                                .text_color(ui.accent_text)
                                                .child(tr("Default agent")),
                                        )
                                    })
                                    .children(region_status::flag_chip(&verdict, ui)),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(meta.join(" · ")),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("settings-agent-toggle-{id}")))
                            .flex_none()
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation()
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                let id = id_for_toggle.clone();
                                settings::update_agent_config(&id, cx, |c| {
                                    c.enabled = !enabled_now
                                });
                                this.claude.update(cx, |store, cx| {
                                    store.refresh_default_factory(cx);
                                });
                                cx.notify();
                            }))
                            .child(ui::switch(
                                SharedString::from(format!("agent-enabled-{id}")),
                                enabled_now,
                                ui,
                            )),
                    )
                    .child(icon(IconName::ChevronRight, ui.dim).size(px(14.))),
            );
        }

        let shared_card = card(tr("Shared for All Agents").into())
            .child(shared_switch(
                "agents-diff-tabs",
                tr("Open edits in a diff tab"),
                tr("Show proposed changes side-by-side with the source before accepting"),
                agents_cfg.diff_tabs,
                |a, on| a.diff_tabs = on,
                cx,
            ))
            .child(shared_switch(
                "agents-flux-tools",
                tr("Flux and plugin tools (MCP)"),
                tr("Give agents LSP diagnostics, navigation, open files, and plugin tools"),
                agents_cfg.flux_tools,
                |a, on| a.flux_tools = on,
                cx,
            ))
            .children(super::components::shared_choices(&agents_cfg, cx))
            .child(shared_switch(
                "agents-share-selection",
                tr("Attach editor selection"),
                tr("Automatically add the selected code as a chip on new messages"),
                agents_cfg.share_selection,
                |a, on| a.share_selection = on,
                cx,
            ))
            .child(shared_switch(
                "agents-restore-sessions",
                tr("Restore open project sessions"),
                tr("Restore chat tabs without starting processes until your first message"),
                agents_cfg.restore_sessions,
                |a, on| a.restore_sessions = on,
                cx,
            ))
            .child(shared_switch(
                "agents-shell-commands",
                tr("Shell commands via !"),
                tr("Run commands in the project root and pass output to the agent"),
                agents_cfg.shell_commands,
                |a, on| a.shell_commands = on,
                cx,
            ))
            .child(shared_switch(
                "agents-system-notifications",
                tr("System notifications"),
                tr("Notify when an agent finishes a turn or waits for an answer in the background"),
                agents_cfg.system_notifications,
                |a, on| a.system_notifications = on,
                cx,
            ));

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_header(
                tr("Agents"),
                tr("Connected agents and shared rules. The default agent's name appears on editor and plugin buttons."),
                ui,
            ))
            .child(connected_card)
            .child(shared_card)
    }
}
