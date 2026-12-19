use gpui::App;

use crate::i18n::{tr, trf};

/// Lists the default and registered agents for a record field on the UI thread.
pub(in crate::plugins) fn agent_options(cx: &App) -> Vec<(String, String)> {
    let default_label = default_label(crate::base::agent_registry::default_agent_name(cx));
    let mut agent_options: Vec<(String, String)> = vec![(String::new(), default_label)];
    for factory in crate::base::agent_registry::all_factories(cx) {
        let desc = factory.descriptor();
        let id = desc.id.as_str();
        // A turned-off agent stays choosable, but says so: actions pinned to it fail.
        let label = if crate::base::agent_registry::agent_settings(id, cx).enabled {
            desc.name.clone()
        } else {
            trf("{0} (turned off)", &[&desc.name])
        };
        agent_options.push((id.to_string(), label));
    }
    agent_options
}

/// Formats the default choice on the UI thread after the registry lookup.
fn default_label(name: Option<String>) -> String {
    match name {
        Some(name) => trf("Default ({0})", &[&name]),
        None => tr("Default agent").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_choice_names_the_agent_when_available() {
        assert_eq!(default_label(Some("Claude".into())), "Default (Claude)");
        assert_eq!(default_label(None), "Default agent");
    }
}
