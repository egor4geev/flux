//! The settings a plugin declares in its manifest, as parameters of Flux.

use flux_plugin::manifest::{SettingKind, SettingSpec};
use gpui::{App, Entity, SharedString};
use serde_json::Value;

use crate::PluginStore;
use crate::base::params::{Choice, Control, Param};
use crate::base::settings;
use crate::i18n::{lang_code, tr};
use crate::model::settings::{KeptSecrets, keep_secret, parse_integer, stored_value};

/// More letters than this in the choices together, or more choices than [`SEGMENTS`], take a menu.
const LETTERS: usize = 34;

const SEGMENTS: usize = 3;

/// The parameter of a plugin's setting: its path in `settings.json`.
pub(crate) fn setting_id(plugin: &str, key: &str) -> String {
    format!("plugins.settings.{plugin}.{key}")
}

/// The parameter of the question before an agent tool of the plugin acts.
pub(crate) fn tool_id(plugin: &str, tool: &str) -> String {
    format!("plugins.confirm_tools.{plugin}.{tool}")
}

/// The heading of the agent tools' switches.
pub(crate) fn tools_heading() -> &'static str {
    tr("Agent tools")
}

/// A text of the plugin's manifest in the interface language, with the agent's name in it.
pub(crate) fn told(
    plugin: &str,
    text: &str,
    plugins: &Entity<PluginStore>,
    cx: &App,
) -> SharedString {
    let text = match plugins.read(cx).plugin(plugin) {
        Some(state) => state.entry.translate(lang_code(), text),
        None => text,
    };
    crate::agents::actions::substitute_agent(text, cx).into()
}

/// The settings of the plugin's manifest and the questions about its agent tools, in the page's order.
pub fn plugin_params(plugin: &str, plugins: &Entity<PluginStore>, cx: &App) -> Vec<Param> {
    let Some(state) = plugins.read(cx).plugin(plugin) else {
        return Vec::new();
    };
    let manifest = &state.entry.manifest;
    let values = settings::plugin_values(plugin, cx);
    let told = |text: &str| told(plugin, text, plugins, cx);
    let mut heading = SharedString::default();
    let mut params = Vec::new();
    for spec in &manifest.settings {
        if matches!(spec.kind, SettingKind::Section) {
            heading = told(&spec.title);
            continue;
        }
        let param = if matches!(spec.kind, SettingKind::Secret) {
            Some(secret_param(plugin, spec, told(&spec.title), plugins, cx))
        } else {
            let value = values.get(&spec.key).unwrap_or(&spec.default);
            setting_param(plugin, spec, value, &told, plugins)
        };
        if let Some(param) = param {
            let hint = spec.description.as_deref().map(told).unwrap_or_default();
            params.push(param.heading(heading.clone()).hint(hint));
        }
    }
    // A tool that always asks (API 0.12) has no switch: there is nothing to turn off.
    let tools = manifest
        .tools
        .iter()
        .filter(|tool| tool.write && !tool.always_ask);
    params.extend(tools.map(|tool| {
        let confirm = settings::confirm_plugin_tool(plugin, &tool.name, cx);
        let (id, name) = (plugin.to_string(), tool.name.clone());
        let set = move |on, _: &mut gpui::Window, cx: &mut App| {
            settings::set_confirm_plugin_tool(&id, &name, on, cx);
        };
        let hint = if confirm {
            tr("Ask before acting")
        } else {
            tr("Runs without confirmation")
        };
        Param::switch(
            tool_id(plugin, &tool.name),
            told(&tool.title),
            confirm,
            true,
            set,
        )
        .heading(tools_heading())
        .hint(hint)
    }));
    params
}

fn secret_param(
    plugin: &str,
    spec: &SettingSpec,
    label: SharedString,
    plugins: &Entity<PluginStore>,
    cx: &App,
) -> Param {
    let (id, key, store) = (plugin.to_string(), spec.key.clone(), plugins.downgrade());
    let kept = KeptSecrets::has(plugin, &spec.key, cx);
    Param::secret(
        setting_id(plugin, &spec.key),
        label,
        kept,
        move |secret, _, cx| {
            if let Some(store) = store.upgrade() {
                keep_secret(&id, &key, secret, &store, cx);
            }
        },
    )
}

/// A setting with a value of its own; none — a heading, a button, a state.
fn setting_param(
    plugin: &str,
    spec: &SettingSpec,
    value: &Value,
    told: &dyn Fn(&str) -> SharedString,
    plugins: &Entity<PluginStore>,
) -> Option<Param> {
    let control = control(&spec.kind, told)?;
    let (id, store, spec_set) = (plugin.to_string(), plugins.downgrade(), spec.clone());
    let param = Param::new(
        setting_id(plugin, &spec.key),
        told(&spec.title),
        control,
        shown(&spec.kind, value),
        shown(&spec.kind, &spec.default),
        move |value, _, cx| {
            let Some(value) = typed(&spec_set.kind, value) else {
                return;
            };
            save_setting(&id, &spec_set, value, &store, cx);
        },
    );
    Some(match spec.kind {
        SettingKind::Integer { min, max } => param.check(move |value| match value {
            Value::String(text) => parse_integer(text, min, max).err(),
            _ => None,
        }),
        _ => param,
    })
}

/// Saves the setting's value (none when it is the manifest's own) and tells the plugin.
pub(crate) fn save_setting(
    plugin: &str,
    spec: &SettingSpec,
    value: Value,
    plugins: &gpui::WeakEntity<PluginStore>,
    cx: &mut App,
) {
    settings::set_plugin_value(plugin, &spec.key, stored_value(value, &spec.default), cx);
    plugins
        .update(cx, |store, cx| {
            store.settings_changed(plugin, cx);
            cx.notify();
        })
        .ok();
}

/// How a setting of this kind is changed.
fn control(kind: &SettingKind, told: &dyn Fn(&str) -> SharedString) -> Option<Control> {
    let placeholder = SharedString::default();
    Some(match kind {
        SettingKind::Bool => Control::Switch,
        SettingKind::Choice(options) => {
            let choices: Vec<Choice> = options
                .iter()
                .map(|option| Choice::new(option.value.clone(), told(&option.title)))
                .collect();
            choose(choices)
        }
        SettingKind::Integer {
            min: Some(min),
            max: Some(max),
        } => Control::Number {
            min: *min,
            max: *max,
            unit: placeholder,
        },
        // A limit on one side only: the text is checked.
        SettingKind::Integer { .. } | SettingKind::String => Control::Text {
            placeholder,
            code: false,
        },
        SettingKind::Text => Control::Area { placeholder },
        SettingKind::StringList => Control::List { placeholder },
        SettingKind::Records(_) => Control::Own(Vec::new()),
        SettingKind::Secret
        | SettingKind::Button { .. }
        | SettingKind::Status
        | SettingKind::Section => return None,
    })
}

/// A few short choices stand side by side, others are in a menu.
pub(crate) fn choose(choices: Vec<Choice>) -> Control {
    let letters: usize = choices
        .iter()
        .map(|choice| choice.label.chars().count())
        .sum();
    if choices.len() <= SEGMENTS && letters <= LETTERS {
        Control::Segments(choices)
    } else {
        Control::Select(choices)
    }
}

/// A number typed as a text is told as one.
fn as_text(kind: &SettingKind) -> bool {
    matches!(kind, SettingKind::Integer { min, max } if min.is_none() || max.is_none())
}

/// The setting's value as its control takes it.
fn shown(kind: &SettingKind, value: &Value) -> Value {
    if as_text(kind) {
        return Value::String(value.as_i64().map(|n| n.to_string()).unwrap_or_default());
    }
    value.clone()
}

/// The control's value as the setting keeps it; none — it can't be kept.
fn typed(kind: &SettingKind, value: &Value) -> Option<Value> {
    if as_text(kind) {
        return value.as_str()?.trim().parse::<i64>().ok().map(Value::from);
    }
    Some(value.clone())
}

#[cfg(test)]
mod tests {
    use flux_plugin::manifest::ChoiceOption;
    use serde_json::json;

    use super::*;

    fn of(kind: SettingKind) -> Option<Control> {
        control(&kind, &|text| text.to_string().into())
    }

    fn options(titles: &[&str]) -> SettingKind {
        SettingKind::Choice(
            titles
                .iter()
                .map(|title| ChoiceOption {
                    value: title.to_lowercase(),
                    title: title.to_string(),
                })
                .collect(),
        )
    }

    #[test]
    fn every_kind_of_setting_has_its_control() {
        assert_eq!(of(SettingKind::Bool), Some(Control::Switch));
        assert!(matches!(
            of(SettingKind::String),
            Some(Control::Text { .. })
        ));
        assert!(matches!(of(SettingKind::Text), Some(Control::Area { .. })));
        assert!(matches!(
            of(SettingKind::StringList),
            Some(Control::List { .. })
        ));
        assert!(matches!(
            of(SettingKind::Records(Vec::new())),
            Some(Control::Own(_))
        ));
        assert!(matches!(
            of(SettingKind::Integer {
                min: Some(1),
                max: Some(60)
            }),
            Some(Control::Number {
                min: 1,
                max: 60,
                ..
            })
        ));
        assert!(matches!(
            of(SettingKind::Integer {
                min: Some(1),
                max: None
            }),
            Some(Control::Text { .. })
        ));
        for none in [
            SettingKind::Status,
            SettingKind::Section,
            SettingKind::Button {
                command: "run".into(),
                argument: None,
            },
        ] {
            assert_eq!(of(none), None);
        }
    }

    #[test]
    fn long_or_many_choices_take_a_menu() {
        assert!(matches!(
            of(options(&["Always", "Never"])),
            Some(Control::Segments(_))
        ));
        assert!(matches!(
            of(options(&["1", "2", "3", "4"])),
            Some(Control::Select(_))
        ));
        let long = "When the address differs from the text";
        assert!(matches!(
            of(options(&["Always", long])),
            Some(Control::Select(_))
        ));
    }

    #[test]
    fn a_number_without_a_limit_is_typed_as_a_text() {
        let kind = SettingKind::Integer {
            min: Some(1),
            max: None,
        };
        assert_eq!(shown(&kind, &json!(12)), json!("12"));
        assert_eq!(typed(&kind, &json!(" 15 ")), Some(json!(15)));
        assert_eq!(typed(&kind, &json!("many")), None);
        assert_eq!(typed(&SettingKind::Bool, &json!(true)), Some(json!(true)));
    }
}
