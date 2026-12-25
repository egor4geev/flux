use flux_plugin::manifest::SettingKind;
use gpui::{App, AppContext as _, Entity, Global, SharedString};

use crate::PluginStore;
use crate::model::settings::{KeptSecrets, read_error, save_error};

impl Global for KeptSecrets {}

impl KeptSecrets {
    /// Whether the secret is kept; not until it was looked for ([`look_for_secrets`]).
    pub(crate) fn has(plugin: &str, key: &str, cx: &App) -> bool {
        cx.try_global::<Self>()
            .and_then(|kept| kept.known.get(&name(plugin, key)))
            == Some(&true)
    }

    /// Why the secret couldn't be read or saved.
    pub(crate) fn error(plugin: &str, key: &str, cx: &App) -> Option<SharedString> {
        cx.try_global::<Self>()?
            .errors
            .get(&name(plugin, key))
            .cloned()
    }

    fn note(&mut self, name: (String, String), result: Result<bool, SharedString>) {
        match result {
            Ok(kept) => {
                self.errors.remove(&name);
                self.known.insert(name, kept);
            }
            Err(error) => {
                self.errors.insert(name, error);
            }
        }
    }
}

fn name(plugin: &str, key: &str) -> (String, String) {
    (plugin.to_string(), key.to_string())
}

/// Looks for the secrets of the plugin's settings in the background: a read may wait for another Flux
/// that writes them. The store is told once each is known.
pub(crate) fn look_for_secrets(plugin: &str, plugins: &Entity<PluginStore>, cx: &mut App) {
    let Some(state) = plugins.read(cx).plugin(plugin) else {
        return;
    };
    let keys: Vec<String> = state
        .entry
        .manifest
        .settings
        .iter()
        .filter(|spec| matches!(spec.kind, SettingKind::Secret))
        .map(|spec| spec.key.clone())
        .collect();
    for key in keys {
        let (id, setting) = name(plugin, &key);
        work(name(plugin, &key), false, plugins, cx, move || {
            flux_plugin::plugin_secret(&id, &setting)
                .map(|secret| secret.is_some())
                .map_err(|error| read_error(&error))
        });
    }
}

/// Keeps the secret, or forgets it, in the background; then the plugin hears of the change.
pub(crate) fn keep_secret(
    plugin: &str,
    key: &str,
    secret: Option<&str>,
    plugins: &Entity<PluginStore>,
    cx: &mut App,
) {
    let (id, setting) = name(plugin, key);
    let secret = secret.map(str::to_string);
    work(name(plugin, key), true, plugins, cx, move || {
        flux_plugin::set_plugin_secret(&id, &setting, secret.as_deref())
            .map(|()| secret.is_some())
            .map_err(|error| save_error(&error))
    });
}

fn work(
    name: (String, String),
    tell: bool,
    plugins: &Entity<PluginStore>,
    cx: &mut App,
    job: impl FnOnce() -> Result<bool, SharedString> + Send + 'static,
) {
    let done = cx.background_spawn(async move { job() });
    let plugins = plugins.downgrade();
    cx.spawn(async move |cx| {
        let result = done.await;
        cx.update(|cx| {
            let saved = result.is_ok();
            let plugin = name.0.clone();
            cx.default_global::<KeptSecrets>().note(name, result);
            plugins
                .update(cx, |store, cx| {
                    if tell && saved {
                        store.settings_changed(&plugin, cx);
                    }
                    cx.notify();
                })
                .ok();
        })
        .ok();
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_keeps_what_was_known() {
        let mut kept = KeptSecrets::default();
        let token = || name("flux.remote", "token");
        kept.note(token(), Ok(true));
        kept.note(token(), Err("Couldn't save: locked".into()));
        assert_eq!(kept.known.get(&token()), Some(&true));
        assert!(kept.errors.contains_key(&token()));
        kept.note(token(), Ok(false));
        assert_eq!(kept.known.get(&token()), Some(&false));
        assert!(kept.errors.is_empty());
    }
}
