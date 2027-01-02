//! Settings for the built-in Codex agent's optional API provider.

use gpui::{App, AppContext as _, SharedString, WeakEntity, Window};
use serde_json::{Value, json};

use crate::agents::AgentStore;
use crate::base::dialog::Dialog;
use crate::base::params::{Control, Param};
use crate::base::settings;
use crate::frame::ui::settings_view::AgentFacts;
use crate::i18n::tr;

use super::agent_params::param_id;

const BASE: &str = "openai_base_url";
const MODEL: &str = "openai_model";
const SAVED: &str = "openai_key_saved_url";

fn refresh(store: &WeakEntity<AgentStore>, cx: &mut App) {
    store.update(cx, |store, cx| store.check_agent("chatgpt", cx)).ok();
}

fn text_param(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    value: &str,
    store: &WeakEntity<AgentStore>,
) -> Param {
    let store = store.clone();
    Param::new(
        param_id("chatgpt", key),
        tr(label),
        Control::Text { placeholder: placeholder.into(), code: true },
        value,
        "",
        move |value, _, cx| {
            let value = value.as_str().unwrap_or_default().trim();
            let value = if key == BASE { value.trim_end_matches('/') } else { value };
            if key == BASE && !value.is_empty() && !flux_codex::gateway::valid_base_url(value) {
                return;
            }
            if key == MODEL && value.chars().any(char::is_control) {
                return;
            }
            settings::update_agent_config("chatgpt", cx, |config| {
                config.custom.insert(key.into(), json!(value));
            });
            refresh(&store, cx);
        },
    )
}

fn bad_base(value: &Value) -> Option<SharedString> {
    let url = value.as_str().unwrap_or_default().trim();
    (!url.is_empty() && !flux_codex::gateway::valid_base_url(url))
        .then(|| tr("Use an HTTPS API base URL or a local HTTP endpoint, without credentials or query parameters.").into())
}

fn save_key(
    base: String,
    value: Option<&str>,
    store: WeakEntity<AgentStore>,
    window: &mut Window,
    cx: &mut App,
) {
    // Recheck the endpoint before saving: a stale settings row must not bind a key elsewhere.
    let current = settings::agent_config("chatgpt", cx);
    if current.custom.get(BASE).and_then(Value::as_str) != Some(base.as_str()) {
        return;
    }
    let secret = value.map(str::to_owned);
    let kept = secret.is_some();
    let key_url = base.clone();
    let done = cx.background_spawn(async move {
        flux_plugin::set_agent_api_key(&key_url, secret.as_deref())
    });
    window.spawn(cx, async move |cx| {
        let result = done.await;
        cx.update(|window, cx| {
            if result.is_err() {
                let _ = Dialog::warning(tr("Could not save API key"))
                    .message(tr("The secure credential store is unavailable. Please try again."))
                    .show(window, cx);
                return;
            }
            settings::update_agent_config("chatgpt", cx, |config| {
                if config.custom.get(BASE).and_then(Value::as_str) == Some(base.as_str()) {
                    if kept {
                        config.custom.insert(SAVED.into(), json!(base));
                    } else {
                        config.custom.remove(SAVED);
                    }
                }
            });
            refresh(&store, cx);
            window.refresh();
        }).ok();
    }).detach();
}

pub(super) fn gateway_params(facts: &AgentFacts, store: &WeakEntity<AgentStore>) -> Vec<Param> {
    if facts.id() != "chatgpt" {
        return Vec::new();
    }
    let value = |key: &str| facts.config.custom.get(key).and_then(Value::as_str).unwrap_or_default();
    let url = value(BASE);
    let valid = flux_codex::gateway::valid_base_url(url);
    let base = text_param(BASE, "OpenAI API base URL", "https://api.openai.com/v1", url, store)
        .check(bad_base)
        .hint(tr("Leave blank to use the existing Codex sign-in. Only Responses-compatible APIs are supported."));
    let model = text_param(MODEL, "Custom API model ID", "gpt-5", value(MODEL), store)
        .hint(tr("Enter the exact model identifier offered by your gateway."))
        .enabled(valid);
    let (key_url, store) = (url.to_owned(), store.clone());
    let key = Param::secret(
        param_id("chatgpt", "openai_api_key"),
        tr("OpenAI API key"),
        valid && value(SAVED) == url,
        move |secret, window, cx| save_key(key_url.clone(), secret, store.clone(), window, cx),
    )
    .hint(tr("Stored securely for this endpoint. New sessions pick up changes."))
    .enabled(valid);
    [base, model, key].into_iter().map(|param| param.heading(tr("Custom OpenAI API"))).collect()
}
