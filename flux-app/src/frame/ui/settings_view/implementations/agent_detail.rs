//! Settings → Agents → one agent: its account, executable, defaults and switches.

use flux_platform::paths::tilde;
use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, PathPromptOptions, SharedString, Window, div, px};

use crate::agents::{self, CliState, region_status};
use crate::base::components as ui;
use crate::base::icons::{self, IconName, icon};
use crate::base::region_guard;
use crate::base::settings;
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::SettingsView;
use crate::i18n::{tr, trf};

impl SettingsView {
    /// Drill-down page for one agent: breadcrumbs `‹ Agents › <Agent>`, CLI header, executable,
    /// probed models/effort/modes, country check + proxy, declarative schema fields, and
    /// capabilities checklist (`03b-settings-gemini.png`).
    pub(super) fn render_agent_detail(&self, agent_id: &str, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let Some(factory) = crate::base::agent_registry::factory(agent_id, cx) else {
            return div().child(tr("Agent not found"));
        };
        let desc = factory.descriptor().clone();
        let caps = *factory.capabilities();
        let cfg = crate::base::agent_registry::agent_settings(agent_id, cx);
        let store = self.claude.read(cx);
        let runtime = store.agent_state(agent_id).cloned().unwrap_or_default();
        let default_id = crate::base::agent_registry::default_factory(cx)
            .descriptor()
            .id
            .as_str()
            .to_string();
        let is_default = default_id == agent_id && cfg.enabled;
        let verdict = region_guard::verdict_for(agent_id, cx);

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

        // Breadcrumb: ‹ Agents › Google Gemini
        let breadcrumb = div()
            .flex()
            .items_center()
            .gap_1p5()
            .text_size(px(theme::TEXT_SM))
            .child(
                div()
                    .id("settings-agents-back")
                    .cursor_pointer()
                    .text_color(ui.accent_text)
                    .hover(|s| s.underline())
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .child(icon(IconName::ArrowLeft, ui.accent_text).size(px(12.)))
                    .child(tr("Agents"))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.select(Section::Agents, window, cx)),
                    ),
            )
            .child(icon(IconName::ChevronRight, ui.dim).size(px(12.)))
            .child(
                div()
                    .text_color(ui.foreground)
                    .font_weight(FontWeight::MEDIUM)
                    .child(desc.full_name.clone()),
            );

        // Header card: tile, CLI label, version badge, default badge, account/limits, action buttons, executable path.
        let version_badge = match &runtime.cli {
            CliState::Ready { version, .. } => Some(version.clone()),
            CliState::SignedOut { version, .. } => version.clone(),
            _ => None,
        };
        let mut status_parts: Vec<String> = Vec::new();
        match &runtime.cli {
            CliState::Ready { account, .. } => {
                if let Some(acct) = account {
                    status_parts.push(trf("Account: {0}", &[acct]));
                } else {
                    status_parts.push(tr("Signed in").to_string());
                }
                if let Some(tier) = &runtime.tier {
                    status_parts.push(tier.clone());
                }
                if let Some(lim) = agents::limits_for(agent_id, cx) {
                    if let Some(w) = lim.five_hour {
                        status_parts.push(format!(
                            "{} {}%",
                            tr("5h"),
                            agents::percent(w.utilization)
                        ));
                    }
                    if let Some(w) = lim.seven_day {
                        status_parts.push(format!(
                            "{} {}%",
                            tr("7d"),
                            agents::percent(w.utilization)
                        ));
                    }
                }
            }
            CliState::SignedOut { .. } => status_parts.push(tr("Sign in required").to_string()),
            CliState::Missing => status_parts.push(tr("Not installed").to_string()),
            // The agent's own words go after Flux's: they are English and technical.
            CliState::Failed(err) => {
                status_parts.push(tr("Doesn't respond").to_string());
                status_parts.push(err.clone());
            }
            CliState::NoGitBash => status_parts.push(tr("Needs Git for Windows").to_string()),
            CliState::Checking => status_parts.push(tr("Checking…").to_string()),
        }

        let id_check = agent_id.to_string();
        let id_default = agent_id.to_string();
        let login_cmd = factory.login_command(&cfg);
        let is_signed_out = matches!(runtime.cli, CliState::SignedOut { .. });
        let id_path_choose = agent_id.to_string();
        let id_path_reset = agent_id.to_string();
        let path_label = |path: &std::path::Path| crate::agents::shorten(&tilde(path), 44);
        let (path_text, path_color) = match (&cfg.executable, runtime.cli.executable()) {
            (Some(path), _) => (path_label(path), ui.foreground),
            (None, Some(executable)) => (path_label(executable), ui.foreground),
            (None, None) if runtime.cli == CliState::Checking => {
                (tr("Looking…").to_string(), ui.dim)
            }
            (None, None) => (tr("Not found").to_string(), ui.warning),
        };
        let has_custom_path = cfg.executable.is_some();

        let header_card = div()
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .border_color(ui.island_border)
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .min_w(px(200.))
                            .flex_1()
                            .child(icons::agent_avatar_tile(&desc, 40., 18., 10., ui))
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
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(ui.foreground)
                                                    .child(desc.full_name.clone()),
                                            )
                                            .children(version_badge.map(|v| {
                                                div()
                                                    .px(px(6.))
                                                    .py(px(1.))
                                                    .rounded(px(ui::RADIUS_SM))
                                                    .bg(UiColors::tint(ui.success, 0.16))
                                                    .text_size(px(theme::TEXT_XS))
                                                    .text_color(ui.success)
                                                    .child(v)
                                            }))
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
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(theme::TEXT_SM))
                                            .text_color(ui.dim)
                                            .child(status_parts.join(" · ")),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .child(
                                ui::text_button("agent-detail-check", tr("Check"), false, ui)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.claude
                                            .update(cx, |s, cx| s.check_agent(&id_check, cx));
                                    })),
                            )
                            .when(!is_default && cfg.enabled, |bar| {
                                bar.child(
                                    ui::text_button(
                                        "agent-detail-make-default",
                                        tr("Make Default"),
                                        false,
                                        ui,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            let id = id_default.clone();
                                            settings::update_agents(cx, |a| a.default = Some(id));
                                            this.claude
                                                .update(cx, |s, cx| s.refresh_default_factory(cx));
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                            .children(login_cmd.map(|cmd| {
                                let label = if is_signed_out {
                                    tr("Sign In")
                                } else {
                                    tr("In Terminal")
                                };
                                let formatted = agents::format_terminal_command(&cmd);
                                let id_watch = agent_id.to_string();
                                let btn = if is_signed_out {
                                    ui::primary_button("agent-detail-login", label, true, ui)
                                } else {
                                    ui::text_button("agent-detail-login", label, false, ui)
                                };
                                btn.on_click(cx.listener(move |this, _, window, cx| {
                                    this.claude.update(cx, |s, cx| {
                                        s.watch_sign_in_for(&id_watch, cx);
                                    });
                                    window.dispatch_action(
                                        Box::new(agents::TypeInTerminal(formatted.clone())),
                                        cx,
                                    );
                                }))
                            })),
                    ),
            )
            .child(ui::divider(ui))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(tr("Executable"))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(tr("Empty — search PATH")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded(px(ui::RADIUS_SM))
                                    .bg(ui.input_background)
                                    .border_1()
                                    .border_color(ui.input_border)
                                    .font_family(theme::code_font())
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(path_color)
                                    .child(path_text),
                            )
                            .child(
                                ui::text_button("agent-path-choose", tr("Choose…"), false, ui)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.choose_agent_executable(
                                            id_path_choose.clone(),
                                            window,
                                            cx,
                                        )
                                    })),
                            )
                            .when(has_custom_path, |r| {
                                r.child(
                                    ui::text_button("agent-path-reset", tr("Reset"), false, ui)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            settings::update_agent_config(
                                                &id_path_reset,
                                                cx,
                                                |c| c.path = None,
                                            );
                                            this.claude.update(cx, |s, cx| {
                                                s.check_agent(&id_path_reset, cx)
                                            });
                                        })),
                                )
                            }),
                    ),
            );

        // New Sessions card: dynamic models, efforts, and modes from the agent factory/probe.
        let model_options: Vec<(Option<String>, String)> =
            std::iter::once((None, tr("Default").to_string()))
                .chain(
                    runtime
                        .models
                        .iter()
                        .map(|m| (Some(m.id.clone()), m.display_name.clone())),
                )
                .collect();
        let efforts_src = if runtime.efforts.is_empty() {
            factory.default_efforts()
        } else {
            runtime.efforts.clone()
        };
        // "Default" is an effort of its own, not the model's: it names it.
        let default_effort = trf(
            "Default: {0}",
            &[&crate::agents::composer::effort_short(
                agents::DEFAULT_EFFORT,
                &efforts_src,
            )],
        );
        let effort_options: Vec<(Option<String>, String)> = std::iter::once((None, default_effort))
            .chain(efforts_src.iter().map(|e| {
                (
                    Some(e.id.clone()),
                    crate::agents::composer::effort_short(&e.id, &efforts_src),
                )
            }))
            .collect();
        let modes_src = if runtime.modes.is_empty() {
            factory.default_modes()
        } else {
            runtime.modes.clone()
        };
        let mode_options: Vec<(Option<String>, String)> =
            std::iter::once((None, tr("Default").to_string()))
                .chain(modes_src.iter().map(|m| {
                    (
                        Some(m.id.clone()),
                        crate::agents::composer::mode_role_label(m.role, &m.name),
                    )
                }))
                .collect();

        let render_pills = |row_id: String,
                            label: &'static str,
                            options: Vec<(Option<String>, String)>,
                            selected: Option<String>,
                            aid: String,
                            setter: fn(&mut settings::AgentConfig, Option<String>),
                            cx: &mut Context<Self>| {
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .px_3()
                .py_1p5()
                .child(div().text_color(ui.text_muted).child(label))
                .child(div().flex().flex_wrap().gap_1().children(
                    options.into_iter().enumerate().map(|(i, (val, title))| {
                        let chosen = selected == val;
                        let aid = aid.clone();
                        div()
                            .id(SharedString::from(format!("{row_id}-{i}")))
                            .h(px(26.))
                            .px(px(9.))
                            .rounded(px(ui::RADIUS_SM))
                            .border_1()
                            .border_color(if chosen {
                                UiColors::tint(ui.accent, 0.45)
                            } else {
                                ui.input_border
                            })
                            .bg(if chosen {
                                ui.accent_soft
                            } else {
                                ui.input_background
                            })
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.hover))
                            .flex()
                            .items_center()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(if chosen { ui.foreground } else { ui.text_muted })
                            .child(title)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                let val = val.clone();
                                settings::update_agent_config(&aid, cx, |c| setter(c, val));
                                cx.notify();
                            }))
                    }),
                ))
        };

        let mut defaults_card =
            card(tr("New Sessions · Lists from Agent").into()).child(render_pills(
                format!("agent-{agent_id}-model"),
                tr("Model"),
                model_options,
                cfg.model.clone(),
                agent_id.to_string(),
                |c, v| c.model = v,
                cx,
            ));
        if effort_options.len() > 1 {
            defaults_card = defaults_card.child(render_pills(
                format!("agent-{agent_id}-effort"),
                tr("Effort"),
                effort_options,
                cfg.effort.clone(),
                agent_id.to_string(),
                |c, v| c.effort = v,
                cx,
            ));
        }
        if mode_options.len() > 1 {
            defaults_card = defaults_card.child(render_pills(
                format!("agent-{agent_id}-mode"),
                tr("Permissions"),
                mode_options,
                cfg.mode.clone(),
                agent_id.to_string(),
                |c, v| c.mode = v,
                cx,
            ));
        }

        // Country Check + Proxy card.
        let id_country_toggle = agent_id.to_string();
        let country_on = cfg.country_check;
        let proxy_choice = match &cfg.proxy {
            flux_agent::ProxyConfig::Custom(_) => 2,
            // The custom pill was chosen and no address is saved yet: its field shows.
            _ if self.custom_proxy_for.as_deref() == Some(agent_id) => 2,
            flux_agent::ProxyConfig::System => 0,
            flux_agent::ProxyConfig::Direct => 1,
        };
        let is_custom_proxy = proxy_choice == 2;
        let proxy_text = self.agent_proxy.read(cx).text().trim().to_string();
        let proxy_typo = (is_custom_proxy
            && !proxy_text.is_empty()
            && !settings::proxy_url_valid(&proxy_text))
        .then(|| {
            div()
                .flex()
                .gap_1p5()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.warning)
                .child(
                    div()
                        .flex_none()
                        .h(px(16.))
                        .flex()
                        .items_center()
                        .child(icon(IconName::Warning, ui.warning).size(px(13.))),
                )
                .child(div().flex_1().min_w_0().child(tr(
                    "Not a proxy address: http://host:port or socks5://host:port. The agent keeps its proxy until it's fixed.",
                )))
        });
        let proxy_pills = div().flex().flex_wrap().gap_1().children(
            [
                (0usize, tr("System proxy")),
                (1, tr("Direct")),
                (2, tr("Custom proxy")),
            ]
            .into_iter()
            .map(|(idx, label)| {
                let chosen = proxy_choice == idx;
                let aid = agent_id.to_string();
                div()
                    .id(SharedString::from(format!("agent-proxy-{agent_id}-{idx}")))
                    .h(px(26.))
                    .px(px(10.))
                    .rounded(px(ui::RADIUS_SM))
                    .border_1()
                    .border_color(if chosen {
                        UiColors::tint(ui.accent, 0.45)
                    } else {
                        ui.input_border
                    })
                    .bg(if chosen {
                        ui.accent_soft
                    } else {
                        ui.input_background
                    })
                    .cursor_pointer()
                    .hover(move |s| s.bg(ui.hover))
                    .flex()
                    .items_center()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(if chosen { ui.foreground } else { ui.text_muted })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let new_proxy = match idx {
                            0 => Some(flux_agent::ProxyConfig::System),
                            1 => Some(flux_agent::ProxyConfig::Direct),
                            // The field shows; an address is saved once there is one.
                            _ => {
                                let text = this.agent_proxy.read(cx).text().trim().to_string();
                                settings::proxy_url_valid(&text)
                                    .then_some(flux_agent::ProxyConfig::Custom(text))
                            }
                        };
                        this.custom_proxy_for = (idx == 2).then(|| aid.clone());
                        this.proxy_commit = None;
                        if let Some(new_proxy) = new_proxy {
                            settings::update_agent_config(&aid, cx, |c| c.proxy = new_proxy);
                        }
                        cx.notify();
                    }))
            }),
        );

        let country_card = card(tr("Country Check").into())
            .child(
                div()
                    .id(SharedString::from(format!("agent-country-check-{agent_id}")))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded(px(ui::RADIUS_MD))
                    .cursor_pointer()
                    .hover(move |s| s.bg(ui.hover))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        settings::update_agent_config(&id_country_toggle, cx, |c| {
                            c.country_check = !country_on
                        });
                        cx.notify();
                    }))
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
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(trf("Block {0} by IP country", &[&desc.name]))
                                    .children(region_status::flag_chip(&verdict, ui)),
                            )
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_SM))
                                    .text_color(ui.dim)
                                    .child(trf(
                                        "Stops only {0} sessions and processes.",
                                        &[&desc.name],
                                    )),
                            ),
                    )
                    .child(ui::switch(
                        SharedString::from(format!("agent-country-switch-{agent_id}")),
                        country_on,
                        ui,
                    )),
            )
            .child(self.render_countries_for(agent_id, &desc.name, country_on, cx))
            .child(self.render_region_now_for(agent_id, cx))
            .child(
                div()
                    .px_3()
                    .py_2()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(tr("Proxy for check and launch"))
                                    .child(
                                        div()
                                            .text_size(px(theme::TEXT_SM))
                                            .text_color(ui.dim)
                                            .child(tr(
                                                "A custom proxy applies to both the agent process and its country check.",
                                            )),
                                    ),
                            )
                            .child(proxy_pills),
                    )
                    .when(is_custom_proxy, |box_div| {
                        box_div
                            .child(self.agent_proxy.clone())
                            .children(proxy_typo)
                    }),
            );

        // Declarative agent-specific settings from `factory.settings_schema()` + extra args.
        let mut specific_card = card(trf("{0} Settings", &[&desc.name]).into());
        for field in factory.settings_schema().to_vec() {
            let field_label = tr(&field.label).to_string();
            let field_desc = field.description.as_deref().map(|d| tr(d).to_string());
            match &field.kind {
                flux_agent::SettingKind::Bool { default } => {
                    let on = cfg
                        .custom
                        .get(&field.key)
                        .and_then(|v| v.as_bool())
                        .unwrap_or(*default);
                    let aid = agent_id.to_string();
                    let key = field.key.clone();
                    specific_card = specific_card.child(
                        div()
                            .id(SharedString::from(format!(
                                "agent-schema-{agent_id}-{}",
                                field.key
                            )))
                            .flex()
                            .items_center()
                            .gap_3()
                            .px_3()
                            .py_2()
                            .rounded(px(ui::RADIUS_MD))
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.hover))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                settings::update_agent_config(&aid, cx, |c| {
                                    c.custom.insert(key.clone(), serde_json::json!(!on));
                                });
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
                                    .child(field_label)
                                    .children(field_desc.map(|d| {
                                        div()
                                            .text_size(px(theme::TEXT_SM))
                                            .text_color(ui.dim)
                                            .child(d)
                                    })),
                            )
                            .child(ui::switch(
                                SharedString::from(format!(
                                    "agent-schema-switch-{agent_id}-{}",
                                    field.key
                                )),
                                on,
                                ui,
                            )),
                    );
                }
                flux_agent::SettingKind::Select { default, options } => {
                    let current = cfg
                        .custom
                        .get(&field.key)
                        .and_then(|v| v.as_str())
                        .unwrap_or(default.as_str())
                        .to_string();
                    let aid = agent_id.to_string();
                    let key = field.key.clone();
                    specific_card = specific_card.child(
                        div()
                            .px_3()
                            .py_2()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(field_label)
                            .child(div().flex().flex_wrap().gap_1().children(
                                options.iter().enumerate().map(|(i, opt)| {
                                    let chosen = current == opt.value;
                                    let aid = aid.clone();
                                    let key = key.clone();
                                    let val = opt.value.clone();
                                    let opt_label = tr(&opt.label).to_string();
                                    div()
                                        .id(SharedString::from(format!(
                                            "agent-schema-sel-{agent_id}-{key}-{i}"
                                        )))
                                        .h(px(26.))
                                        .px(px(9.))
                                        .rounded(px(ui::RADIUS_SM))
                                        .border_1()
                                        .border_color(if chosen {
                                            UiColors::tint(ui.accent, 0.45)
                                        } else {
                                            ui.input_border
                                        })
                                        .bg(if chosen {
                                            ui.accent_soft
                                        } else {
                                            ui.input_background
                                        })
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .text_size(px(theme::TEXT_SM))
                                        .text_color(if chosen {
                                            ui.foreground
                                        } else {
                                            ui.text_muted
                                        })
                                        .child(opt_label)
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            settings::update_agent_config(&aid, cx, |c| {
                                                c.custom
                                                    .insert(key.clone(), serde_json::json!(val));
                                            });
                                            cx.notify();
                                        }))
                                }),
                            )),
                    );
                }
                flux_agent::SettingKind::Text { .. }
                | flux_agent::SettingKind::StringList { .. } => {}
            }
        }
        specific_card = specific_card.child(
            div()
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .text_color(ui.text_muted)
                        .child(tr("Additional arguments")),
                )
                .child(self.claude_args.clone()),
        );

        // Capabilities summary card: "What <Agent> can do in Flux".
        let cap_rows: Vec<(bool, &'static str)> = vec![
            (caps.file_rollback, tr("Edits with diff, review & rollback")),
            (
                caps.questions || caps.plan_approval,
                tr("Multiple-choice questions & plan"),
            ),
            (caps.mcp_tools, tr("Flux and plugin tools")),
            (caps.history, tr("Session history & resume")),
            (
                caps.images || caps.context_usage,
                tr("Images & context usage"),
            ),
            (caps.rate_limits, tr("Subscription limits (5 h & weekly)")),
            (
                caps.edit_diff_before_accept,
                tr("Edit proposed diff before accepting"),
            ),
            (caps.live_subagents, tr("Live subagent progress")),
        ];
        let caps_card = card(trf("What {0} can do in Flux", &[&desc.name]).into()).child(
            div()
                .px_3()
                .pb_2()
                .pt_1()
                .flex()
                .flex_wrap()
                .gap_x_4()
                .gap_y_1p5()
                .children(cap_rows.into_iter().map(|(ok, label)| {
                    div()
                        .min_w(px(210.))
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(if ok { ui.text_muted } else { ui.dim })
                        .child(if ok {
                            icon(IconName::Check, ui.success).size(px(12.))
                        } else {
                            icon(IconName::Minus, ui.dim).size(px(12.))
                        })
                        .child(label)
                })),
        );

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(breadcrumb)
            .child(header_card)
            .child(defaults_card)
            .child(country_card)
            .child(specific_card)
            .child(caps_card)
    }

    /// "Choose…": picks an agent executable from a file panel and re-probes that agent.
    fn choose_agent_executable(
        &mut self,
        agent_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("Choose").into()),
        });
        let store = self.claude.downgrade();
        window
            .spawn(cx, async move |cx| {
                let Ok(Ok(Some(paths))) = paths.await else {
                    return;
                };
                let Some(path) = paths.into_iter().next() else {
                    return;
                };
                cx.update(|_, cx| {
                    settings::update_agent_config(&agent_id, cx, |c| c.path = Some(path));
                    store
                        .update(cx, |store, cx| store.check_agent(&agent_id, cx))
                        .ok();
                })
                .ok();
            })
            .detach();
    }
}
