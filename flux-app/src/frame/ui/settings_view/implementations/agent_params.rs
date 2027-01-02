//! The parameters of one agent. What differs between agents comes from the agent itself: its countries, its
//! models and modes, the settings only it has.

use std::path::PathBuf;
use std::rc::Rc;

use flux_agent::{ModeRole, ProxyConfig, SettingField, SettingKind, region};
use gpui::{App, SharedString, WeakEntity, Window};
use serde_json::{Value, json};

use crate::agents::{self, AgentStore, composer};
use crate::base::dialog::Dialog;
use crate::base::params::{Choice, Control, Param};
use crate::base::settings::{self, AgentConfig};
use crate::frame::ui::settings_view::AgentFacts;
use crate::i18n::{tr, trf};

/// What the "own proxy" choice is while there is no address: kept by the page.
type OwnProxy = Rc<dyn Fn(Option<&str>, &mut App)>;

/// The id of an agent's parameter: its path in `settings.json`.
pub(in crate::frame::ui::settings_view) fn param_id(agent: &str, key: &str) -> SharedString {
    format!("agents.{agent}.{key}").into()
}

/// The agent's parameters, in the page's order. `own_proxy` remembers the agent whose own proxy was chosen
/// before there is an address to save.
pub(in crate::frame::ui::settings_view) fn agent_params(
    facts: &AgentFacts,
    store: &WeakEntity<AgentStore>,
    own_proxy: OwnProxy,
) -> Vec<Param> {
    let mut params = vec![enabled(facts, store.clone()), path(facts, store.clone())];
    params.extend(super::agent_gateway::gateway_params(facts, store));
    params.extend(new_sessions(facts));
    params.extend(country(facts));
    params.extend(proxy(facts, own_proxy));
    params.extend(own(facts, store));
    let agent = facts.agent();
    let names = format!(
        "{} {} {} {}",
        agent.name,
        agent.full_name,
        agent.cli_label,
        facts.program()
    );
    params
        .into_iter()
        .map(|param| {
            let words = format!("{names} {}", param.words);
            param.words(words)
        })
        .collect()
}

/// Changes what the agent's settings say.
fn change(agent: &str, cx: &mut App, change: impl FnOnce(&mut AgentConfig)) {
    settings::update_agent_config(agent, cx, change);
}

fn enabled(facts: &AgentFacts, store: WeakEntity<AgentStore>) -> Param {
    let id = facts.id().to_string();
    Param::switch(
        param_id(&id, "enabled"),
        trf("{0} is on", &[&facts.agent().full_name]),
        facts.config.enabled,
        AgentConfig::default().enabled,
        move |on, _, cx| {
            change(&id, cx, |config| config.enabled = on);
            store
                .update(cx, |store, cx| store.refresh_default_factory(cx))
                .ok();
        },
    )
    .heading(tr("Connection"))
    .hint(tr(
        "An agent that is off isn't offered in new chats and on buttons.",
    ))
    .words(tr("turn off disable"))
}

/// The program: chosen by the user or found on the search path. The page draws its control.
fn path(facts: &AgentFacts, store: WeakEntity<AgentStore>) -> Param {
    let id = facts.id().to_string();
    let chosen = facts.config.path.as_ref();
    Param::new(
        param_id(&id, "path"),
        tr("Executable"),
        Control::Own(Vec::new()),
        chosen.map_or(Value::Null, |path| json!(path.to_string_lossy())),
        Value::Null,
        move |value, _, cx| {
            let path = value.as_str().map(PathBuf::from);
            change(&id, cx, |config| config.path = path);
            check(&store, &id, cx);
        },
    )
    .heading(tr("Connection"))
    .hint(trf(
        "Empty — {0} is looked for in PATH.",
        &[&facts.program()],
    ))
    .words(tr("path cli file binary"))
}

/// Asks the agent's program again.
fn check(store: &WeakEntity<AgentStore>, agent: &str, cx: &mut App) {
    store
        .update(cx, |store: &mut AgentStore, cx| {
            store.check_agent(agent, cx)
        })
        .ok();
}

/// A choice of what the agent offers, "as the agent decides" first. One saved before and not offered now
/// stays among the choices: it is still what new sessions get.
fn offered(
    default: SharedString,
    options: Vec<(String, String)>,
    saved: Option<&str>,
    name: impl Fn(&str) -> String,
) -> Vec<Choice> {
    let missing = saved.filter(|saved| !options.iter().any(|(id, _)| id == saved));
    std::iter::once(Choice::new(Value::Null, default))
        .chain(
            options
                .iter()
                .map(|(id, name)| Choice::new(id.clone(), name.clone())),
        )
        .chain(missing.map(|id| Choice::new(id, name(id))))
        .collect()
}

/// What a new session starts with.
fn new_sessions(facts: &AgentFacts) -> Vec<Param> {
    let models = facts.runtime.models.iter();
    let models = models.map(|model| (model.id.clone(), model.display_name.clone()));
    let model = choice(
        facts,
        "model",
        tr("Model"),
        offered(
            tr("Default").into(),
            models.collect(),
            facts.config.model.as_deref(),
            composer::model_label,
        ),
        facts.config.model.as_deref(),
        |config, model| config.model = model,
    )
    .hint(trf("{0} tells the list.", &[&facts.agent().cli_label]));
    let mut params = vec![model];
    params.extend(effort(facts));
    params.extend(mode(facts));
    params
        .into_iter()
        .map(|param| param.heading(tr("New sessions")))
        .collect()
}

fn choice(
    facts: &AgentFacts,
    key: &str,
    label: &'static str,
    choices: Vec<Choice>,
    value: Option<&str>,
    set: fn(&mut AgentConfig, Option<String>),
) -> Param {
    let id = facts.id().to_string();
    Param::new(
        param_id(&id, key),
        label,
        Control::Select(choices),
        value.map_or(Value::Null, Value::from),
        Value::Null,
        move |value, _, cx| {
            let value = value.as_str().map(str::to_string);
            change(&id, cx, |config| set(config, value));
        },
    )
}

/// `None` — the agent has no levels to choose from.
fn effort(facts: &AgentFacts) -> Option<Param> {
    let efforts = if facts.runtime.efforts.is_empty() {
        facts.factory.default_efforts()
    } else {
        facts.runtime.efforts.clone()
    };
    if efforts.is_empty() {
        return None;
    }
    let short = |id: &str| composer::effort_short(id, &efforts);
    let options = efforts
        .iter()
        .map(|effort| (effort.id.clone(), short(&effort.id)));
    let choices = offered(
        // The level Flux asks for by itself, by its name: it isn't the model's.
        trf("Default: {0}", &[&short(agents::DEFAULT_EFFORT)]).into(),
        options.collect(),
        facts.config.effort.as_deref(),
        short,
    );
    let effort = facts.config.effort.as_deref();
    let param = choice(
        facts,
        "effort",
        tr("Effort"),
        choices,
        effort,
        |config, effort| config.effort = effort,
    );
    Some(
        param
            .hint(tr("How much the model reasons before it answers."))
            .words(tr("thinking reasoning")),
    )
}

/// `None` — the agent has no modes to choose from. "Bypass permissions" is saved only after a question.
fn mode(facts: &AgentFacts) -> Option<Param> {
    let modes = if facts.runtime.modes.is_empty() {
        facts.factory.default_modes()
    } else {
        facts.runtime.modes.clone()
    };
    if modes.is_empty() {
        return None;
    }
    let options = modes.iter().map(|mode| {
        (
            mode.id.clone(),
            composer::mode_role_label(mode.role, &mode.name),
        )
    });
    let saved = facts.config.mode.as_deref();
    let choices = offered(
        tr("Default").into(),
        options.collect(),
        saved,
        str::to_string,
    );
    let bypass = modes
        .iter()
        .filter(|mode| mode.role == ModeRole::BypassPermissions);
    let bypass: Vec<String> = bypass.map(|mode| mode.id.clone()).collect();
    let (id, name) = (facts.id().to_string(), facts.agent().name.clone());
    Some(
        Param::new(
            param_id(&id, "mode"),
            tr("Permissions"),
            Control::Select(choices),
            saved.map_or(Value::Null, Value::from),
            Value::Null,
            move |value, window, cx| {
                let mode = value.as_str().map(str::to_string);
                if mode.as_ref().is_some_and(|mode| bypass.contains(mode)) {
                    return ask_bypass(id.clone(), &name, mode, window, cx);
                }
                change(&id, cx, |config| config.mode = mode);
            },
        )
        .hint(tr("Each chat can have a mode of its own."))
        .words(tr("mode permissions allow bypass")),
    )
}

/// No questions at all in every new chat: only after this one.
fn ask_bypass(agent: String, name: &str, mode: Option<String>, window: &mut Window, cx: &mut App) {
    let answer = Dialog::warning(tr("Bypass permissions in new chats?"))
        .message(trf(
            "{0} will edit files and run commands without asking in every new chat.",
            &[&name],
        ))
        .danger(tr("Turn on"))
        .cancel(tr("Cancel"))
        .show(window, cx);
    window
        .spawn(cx, async move |cx| {
            if answer.await == Some(0) {
                cx.update(|window, cx| {
                    change(&agent, cx, |config| config.mode = mode);
                    window.refresh();
                })
                .ok();
            }
        })
        .detach();
}

/// The countries as the user types them.
fn listed(codes: &[String]) -> String {
    codes.join(", ")
}

fn wrong_countries(value: &Value) -> Option<SharedString> {
    let wrong = region::invalid_codes(value.as_str().unwrap_or_default());
    (!wrong.is_empty()).then(|| {
        trf(
            "Not country codes: {0}. The list stays as it was until they are fixed.",
            &[&wrong.join(", ")],
        )
        .into()
    })
}

fn country(facts: &AgentFacts) -> [Param; 2] {
    let id = facts.id().to_string();
    let name = &facts.agent().name;
    let on = Param::switch(
        param_id(&id, "country_check"),
        trf("Block {0} by IP country", &[name]),
        facts.config.country_check,
        AgentConfig::default().country_check,
        {
            let id = id.clone();
            move |on, _, cx| change(&id, cx, |config| config.country_check = on)
        },
    )
    .hint(trf("Stops only {0} sessions and processes.", &[name]))
    .words(tr("region geolocation vpn"));
    let countries = Param::new(
        param_id(&id, "blocked_countries"),
        tr("Blocked countries"),
        Control::Text {
            placeholder: "RU, BY".into(),
            code: true,
        },
        listed(&facts.config.blocked_countries),
        listed(&facts.agent().default_blocked_countries),
        move |value, _, cx| {
            let codes = region::parse_codes(value.as_str().unwrap_or_default());
            change(&id, cx, |config| config.blocked_countries = codes);
        },
    )
    .check(wrong_countries)
    .hint(tr(
        "Two-letter country codes, separated by commas: RU, BY, IR.",
    ))
    .words(tr("region geolocation vpn"))
    .enabled(facts.config.country_check);
    [on, countries].map(|param| param.heading(tr("Country Check")))
}

fn wrong_proxy(value: &Value) -> Option<SharedString> {
    let url = value.as_str().unwrap_or_default().trim();
    (!url.is_empty() && !settings::proxy_url_valid(url)).then(|| {
        tr("Not a proxy address: http://host:port or socks5://host:port. The agent keeps its proxy until it's fixed.").into()
    })
}

/// Which way the agent goes to the network; its own address has a field, shown while it is chosen.
fn proxy(facts: &AgentFacts, own_proxy: OwnProxy) -> Vec<Param> {
    let id = facts.id().to_string();
    let way = match &facts.config.proxy {
        _ if facts.own_proxy => "own",
        ProxyConfig::Custom(_) => "own",
        ProxyConfig::System => "system",
        ProxyConfig::Direct => "direct",
    };
    let ways = vec![
        Choice::new("system", tr("System")),
        Choice::new("direct", tr("Direct")),
        Choice::new("own", tr("Own")),
    ];
    let choose = {
        let (id, own_proxy) = (id.clone(), own_proxy.clone());
        move |value: &Value, _: &mut Window, cx: &mut App| {
            let proxy = match value.as_str() {
                Some("system") => ProxyConfig::System,
                Some("direct") => ProxyConfig::Direct,
                // The field shows; an address is saved once there is one.
                Some("own") => return own_proxy(Some(&id), cx),
                _ => return,
            };
            own_proxy(None, cx);
            change(&id, cx, |config| config.proxy = proxy);
        }
    };
    let way_param = Param::new(
        param_id(&id, "proxy"),
        tr("Proxy for check and launch"),
        Control::Segments(ways),
        way,
        "system",
        choose,
    )
    .hint(tr(
        "Applies to both the agent's process and its country check.",
    ))
    .words(tr("proxy network vpn"));
    let mut params = vec![way_param];
    if way == "own" {
        let url = match &facts.config.proxy {
            ProxyConfig::Custom(url) => url.as_str(),
            _ => "",
        };
        let mut address = Param::new(
            param_id(&id, "proxy_url"),
            tr("Proxy address"),
            Control::Text {
                placeholder: "http://127.0.0.1:7890".into(),
                code: true,
            },
            url,
            "",
            move |value, _, cx| {
                let url = value.as_str().unwrap_or_default().trim().to_string();
                if settings::proxy_url_valid(&url) {
                    change(&id, cx, |config| config.proxy = ProxyConfig::Custom(url));
                    own_proxy(None, cx);
                }
            },
        )
        .check(wrong_proxy)
        .words(tr("proxy network vpn"));
        // It is a part of the choice above: that one counts as changed and goes back.
        address.default = None;
        params.push(address);
    }
    params
        .into_iter()
        .map(|param| param.heading(tr("Proxy")))
        .collect()
}

/// What only this agent has, as it declares it, and the arguments of its program.
fn own(facts: &AgentFacts, store: &WeakEntity<AgentStore>) -> Vec<Param> {
    let heading = trf("{0} Settings", &[&facts.agent().name]);
    let fields = facts.factory.settings_schema().iter();
    let mut params: Vec<Param> = fields.map(|field| own_field(facts, field, store)).collect();
    let id = facts.id().to_string();
    params.push(
        Param::new(
            param_id(&id, "extra_args"),
            tr("Additional arguments"),
            Control::Text {
                placeholder: "--add-dir ../shared".into(),
                code: true,
            },
            facts.config.extra_args.join(" "),
            "",
            move |value, _, cx| {
                let args = value.as_str().unwrap_or_default().split_whitespace();
                let args = args.map(str::to_string).collect();
                change(&id, cx, |config| config.extra_args = args);
            },
        )
        .hint(trf(
            "Given to {0} when it starts, separated by spaces.",
            &[&facts.program()],
        ))
        .words(tr("flags command line")),
    );
    params
        .into_iter()
        .map(|param| param.heading(heading.clone()))
        .collect()
}

/// A setting the agent declares: its kind makes the control.
fn own_field(facts: &AgentFacts, field: &SettingField, store: &WeakEntity<AgentStore>) -> Param {
    let (control, default) = match &field.kind {
        SettingKind::Bool { default } => (Control::Switch, json!(default)),
        SettingKind::Select { default, options } => {
            let choices: Vec<Choice> = options
                .iter()
                .map(|option| Choice::new(option.value.clone(), tr(&option.label).to_string()))
                .collect();
            (Control::Select(choices), json!(default))
        }
        SettingKind::Text {
            default,
            placeholder,
        } => {
            let placeholder = placeholder.clone().unwrap_or_default().into();
            let control = Control::Text {
                placeholder,
                code: false,
            };
            (control, json!(default))
        }
        SettingKind::StringList {
            default,
            placeholder,
        } => {
            let placeholder = placeholder.clone().unwrap_or_default().into();
            (Control::List { placeholder }, json!(default))
        }
    };
    let saved = facts.config.custom.get(&field.key);
    // A value of another kind (a file edited by hand) is not a value.
    let saved =
        saved.filter(|value| std::mem::discriminant(*value) == std::mem::discriminant(&default));
    let (agent, key, store) = (facts.id().to_string(), field.key.clone(), store.clone());
    let param = Param::new(
        param_id(&agent, &format!("custom.{key}")),
        tr(&field.label).to_string(),
        control,
        saved.cloned().unwrap_or_else(|| default.clone()),
        default,
        move |value, _, cx| {
            change(&agent, cx, |config| {
                config.custom.insert(key.clone(), value.clone());
            });
            store.update(cx, |_, cx| cx.notify()).ok();
        },
    );
    let words = match field.key.as_str() {
        "sandbox" | "approval_policy" | "skip_permissions" => tr("mode permissions allow bypass"),
        _ => "",
    };
    let hint = field.description.as_deref().map(tr).unwrap_or_default();
    param.hint(hint.to_string()).words(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::CliState;
    use crate::frame::ui::settings_view::implementations::agent_facts::tests::{
        factories, facts, ready,
    };

    fn params(facts: &AgentFacts) -> Vec<Param> {
        agent_params(facts, &WeakEntity::new_invalid(), Rc::new(|_, _| {}))
    }

    fn find(params: &[Param], id: &str) -> Param {
        let found = params.iter().find(|param| param.id == id);
        found.unwrap_or_else(|| panic!("no {id}")).clone()
    }

    #[test]
    fn every_agent_has_its_parameters_and_none_is_changed_out_of_the_box() {
        for factory in factories() {
            let facts = facts(factory, ready());
            let id = facts.id().to_string();
            let params = params(&facts);
            let common = [
                "enabled",
                "path",
                "model",
                "effort",
                "mode",
                "country_check",
                "blocked_countries",
                "proxy",
                "extra_args",
            ];
            for key in common {
                find(&params, &format!("agents.{id}.{key}"));
            }
            let changed: Vec<&Param> = params.iter().filter(|param| param.changed()).collect();
            assert!(changed.is_empty(), "{id}: {}", changed[0].id);
            assert_eq!(
                find(&params, &format!("agents.{id}.blocked_countries")).value,
                json!("RU")
            );
            let own = facts.factory.settings_schema().len();
            assert_eq!(params.len(), common.len() + own + if id == "chatgpt" { 3 } else { 0 }, "{id}");
            // The headings come one after another: the page draws each once.
            let mut headings: Vec<&str> =
                params.iter().map(|param| param.heading.as_ref()).collect();
            headings.dedup();
            let met = headings.len();
            headings.sort_unstable();
            headings.dedup();
            assert_eq!(met, headings.len(), "{id}: a heading is torn apart");
        }
    }

    #[test]
    fn a_saved_model_the_agent_no_longer_offers_stays_among_the_choices() {
        let [claude, ..] = factories();
        let mut facts = facts(claude, ready());
        facts.config.model = Some("opus-old".into());
        let model = find(&params(&facts), "agents.claude.model");
        assert!(model.changed());
        assert_eq!(model.control.choices().len(), 2);
        assert_eq!(model.control.chosen(&model.value), Some(1));
    }

    #[test]
    fn the_countries_are_told_wrong_before_they_are_saved() {
        let [claude, ..] = factories();
        let countries = find(
            &params(&facts(claude, CliState::Missing)),
            "agents.claude.blocked_countries",
        );
        assert!(countries.error(&json!("RU, by ir")).is_none());
        assert!(countries.error(&json!("")).is_none());
        let wrong = countries.error(&json!("RU, Russia, B")).unwrap();
        assert!(wrong.contains("Russia, B"), "{wrong}");
    }

    #[test]
    fn the_address_of_a_proxy_shows_only_for_an_own_one() {
        let [_, chatgpt, _] = factories();
        let mut facts = facts(chatgpt, ready());
        let address = "agents.chatgpt.proxy_url";
        assert!(params(&facts).iter().all(|param| param.id != address));
        // Chosen, not typed yet.
        facts.own_proxy = true;
        let shown = params(&facts);
        assert_eq!(find(&shown, "agents.chatgpt.proxy").value, json!("own"));
        assert_eq!(find(&shown, address).value, json!(""));
        facts.own_proxy = false;
        facts.config.proxy = ProxyConfig::Custom("socks5://127.0.0.1:1080".into());
        let shown = params(&facts);
        let url = find(&shown, address);
        assert_eq!(url.value, json!("socks5://127.0.0.1:1080"));
        assert!(!url.changed() && find(&shown, "agents.chatgpt.proxy").changed());
        assert!(url.error(&json!("127.0.0.1:1080")).is_some());
        assert!(url.error(&json!("http://127.0.0.1:7890")).is_none());
    }

    #[test]
    fn a_setting_of_the_agent_edited_by_hand_into_nonsense_is_its_default() {
        let [_, chatgpt, _] = factories();
        let mut facts = facts(chatgpt, ready());
        facts.config.custom.insert("sandbox".into(), json!(7));
        let id = "agents.chatgpt.custom.sandbox";
        assert_eq!(find(&params(&facts), id).value, json!("workspace-write"));
        facts
            .config
            .custom
            .insert("sandbox".into(), json!("read-only"));
        assert!(find(&params(&facts), id).changed());
    }

    #[test]
    fn permissions_are_found_at_every_agent() {
        let query = crate::base::params::Query::new("permissions");
        for factory in factories() {
            let facts = facts(factory, ready());
            let params = params(&facts);
            let found = params.iter().filter(|param| param.score(&query, "") > 0);
            let ids: Vec<&str> = found.map(|param| param.id.as_ref()).collect();
            let mode = format!("agents.{}.mode", facts.id());
            assert!(ids.contains(&mode.as_str()), "{ids:?}");
        }
    }
}
