use flux_agent::{EffortOption, ModeOption, ModeRole, ModelOption};
use flux_base::i18n::tr;
use gpui::SharedString;

/// A model id as people say it: "claude-opus-5-5" → "Opus 5.5", "claude-haiku-4-5-20251001" →
/// "Haiku 4.5", "gemini-4-neon" → "Gemini 4 Neon", "gpt-6.3-astra" → "GPT-6.3-Astra" (as ChatGPT
/// names its models).
pub fn model_label(id: &str) -> String {
    let title_case = |word: &str| -> String {
        let mut chars = word.chars();
        chars
            .next()
            .map(|first| first.to_uppercase().chain(chars).collect())
            .unwrap_or_default()
    };
    if let Some(rest) = id.strip_prefix("gpt-").filter(|rest| !rest.is_empty()) {
        let words = rest.split('-').filter(|word| !word.is_empty());
        return std::iter::once("GPT".to_string())
            .chain(words.map(title_case))
            .collect::<Vec<_>>()
            .join("-");
    }
    let id = id.strip_prefix("claude-").unwrap_or(id);
    let parts: Vec<&str> = id
        .split('-')
        .filter(|part| !part.is_empty())
        .filter(|part| !(part.len() == 8 && part.chars().all(|c| c.is_ascii_digit())))
        .collect();
    if parts.is_empty() {
        return id.to_string();
    }
    let mut out = title_case(parts[0]);
    for pair in parts.windows(2) {
        let (prev, next) = (pair[0], pair[1]);
        let both_numeric =
            prev.chars().all(|c| c.is_ascii_digit()) && next.chars().all(|c| c.is_ascii_digit());
        if both_numeric {
            out.push('.');
            out.push_str(next);
        } else {
            out.push(' ');
            out.push_str(&title_case(next));
        }
    }
    out
}

pub fn mode_role_label(role: ModeRole, fallback: &str) -> String {
    match role {
        ModeRole::Default => tr("Ask before edits").to_string(),
        ModeRole::AcceptEdits => tr("Accept edits").to_string(),
        ModeRole::Plan => tr("Plan mode").to_string(),
        // The CLI's "don't ask" refuses whatever isn't allowed in advance: named for what it does
        // (0.4.1 — read as "go ahead without asking", it left Claude unable to edit).
        ModeRole::DontAsk => tr("Allowed only").to_string(),
        ModeRole::Auto => tr("Auto mode").to_string(),
        ModeRole::BypassPermissions => tr("Bypass permissions").to_string(),
        ModeRole::Custom => fallback.to_string(),
    }
}

/// What a mode allows, in a line under its name in the picker; an agent's own mode says it itself.
pub(crate) fn mode_detail(mode: &ModeOption) -> String {
    match mode.role {
        ModeRole::Default => tr("Confirm edits and commands by the agent's rules.").to_string(),
        ModeRole::AcceptEdits => tr("Allow file edits in the project.").to_string(),
        ModeRole::Plan => tr("Explore the project without editing it.").to_string(),
        ModeRole::DontAsk => tr("Decline whatever isn't allowed in advance.").to_string(),
        ModeRole::Auto => tr("Let the agent judge which actions are safe.").to_string(),
        ModeRole::BypassPermissions => tr("Edits and commands without asking.").to_string(),
        ModeRole::Custom => mode.description.clone(),
    }
}

pub(crate) fn mode_label(available: &[ModeOption], id: &str) -> String {
    match available.iter().find(|mode| mode.id == id) {
        Some(mode) => mode_role_label(mode.role, &mode.name),
        None => id.to_string(),
    }
}

pub(crate) fn mode_role(available: &[ModeOption], id: &str) -> ModeRole {
    available
        .iter()
        .find(|mode| mode.id == id)
        .map_or(ModeRole::Default, |mode| mode.role)
}
/// The model of `models` a session runs, whose effort levels and Auto mode the field offers: the
/// one `reported` names — a draft holds the settings' alias ("opus", "gemini-4-neon") — else the
/// one it resolved to (a running Claude reports "claude-opus-5-5"; when several aliases resolve to
/// it, `preferred`, the settings' choice, wins, then the first), else one with its name. Nothing
/// reported — `preferred`, else "default".
pub(crate) fn find_model<'a>(
    models: &'a [ModelOption],
    reported: Option<&str>,
    preferred: Option<&str>,
) -> Option<&'a ModelOption> {
    let Some(id) = reported else {
        let value = preferred.unwrap_or("default");
        return models.iter().find(|model| model.id == value);
    };
    if let Some(model) = models.iter().find(|model| model.id == id) {
        return Some(model);
    }
    let resolving: Vec<&ModelOption> = models
        .iter()
        .filter(|model| model.resolved.as_deref() == Some(id))
        .collect();
    if let Some(model) = resolving
        .iter()
        .find(|model| Some(model.id.as_str()) == preferred)
        .or(resolving.first())
    {
        return Some(model);
    }
    let name = model_label(id);
    models.iter().find(|model| model.display_name == name)
}

/// Effort as the footer and settings show it.
pub fn effort_short(effort: &str, available: &[EffortOption]) -> String {
    match effort {
        "none" => tr("None").to_string(),
        "minimal" => tr("Minimal").to_string(),
        "low" => tr("Low").to_string(),
        "medium" => tr("Medium").to_string(),
        "high" => tr("High").to_string(),
        "xhigh" => tr("Extra high").to_string(),
        "max" => tr("Max").to_string(),
        "ultra" => tr("Ultra").to_string(),
        "persistent" => tr("Persistent").to_string(),
        _ => available
            .iter()
            .find(|option| option.id == effort)
            .map(|option| option.name.clone())
            .unwrap_or_else(|| effort.to_string()),
    }
}

/// ⇧⇥: the CLI's cycle of the everyday modes, Auto mode among them when the model has it.
pub(crate) fn next_mode(available: &[ModeOption], current: &str, auto: bool) -> Option<String> {
    let find = |role: ModeRole| {
        available
            .iter()
            .find(|mode| mode.role == role)
            .map(|mode| mode.id.clone())
    };
    let current_role = mode_role(available, current);
    let target = match current_role {
        ModeRole::Default => find(ModeRole::AcceptEdits),
        ModeRole::AcceptEdits => find(ModeRole::Plan),
        ModeRole::Plan if auto => find(ModeRole::Auto).or_else(|| find(ModeRole::Default)),
        _ => find(ModeRole::Default),
    };
    if target.is_some() {
        return target;
    }
    // Custom-mode agents: cycle through non-bypass modes in order.
    let cycle: Vec<&ModeOption> = available
        .iter()
        .filter(|mode| !matches!(mode.role, ModeRole::BypassPermissions | ModeRole::DontAsk))
        .collect();
    if cycle.is_empty() {
        return None;
    }
    let pos = cycle.iter().position(|mode| mode.id == current);
    let next = pos.map_or(0, |index| (index + 1) % cycle.len());
    Some(cycle[next].id.clone())
}

/// The modes the picker offers: the agent's own (Auto mode where the model has it) and Bypass
/// permissions — Flux starts `claude` allowing it — the last, apart from the others.
pub(crate) fn menu_modes<'a>(
    available: &'a [ModeOption],
    current: &str,
    auto: bool,
) -> Vec<&'a ModeOption> {
    let (bypass, mut modes): (Vec<_>, Vec<_>) = available
        .iter()
        .filter(|mode| mode.role != ModeRole::Auto || auto || mode.id == current)
        .partition(|mode| mode.role == ModeRole::BypassPermissions);
    modes.extend(bypass);
    modes
}

/// A model as the field and its menu name it. The account's default is named after the model behind
/// it: from "Default (Opus 5.5)" or from its description ("Opus 5.5 · Most capable").
pub(crate) fn option_name(model: &ModelOption) -> String {
    if model.id != "default" {
        return model.display_name.clone();
    }
    let inside = model
        .display_name
        .split_once('(')
        .and_then(|(_, rest)| rest.split_once(')'))
        .map(|(name, _)| name.trim())
        .filter(|name| !name.eq_ignore_ascii_case("recommended"));
    let described = model.description.split(" · ").next().map(str::trim);
    inside
        .or(described)
        .filter(|name| !name.is_empty() && name.chars().count() < 24)
        .unwrap_or(&model.display_name)
        .to_string()
}

/// Names the reported model for the footer on the UI thread.
pub(crate) fn reported_model_name(models: &[ModelOption], id: &str) -> SharedString {
    models
        .iter()
        .find(|model| model.id == id || model.resolved.as_deref() == Some(id))
        .map_or_else(|| model_label(id), option_name)
        .into()
}

/// "Opus 5.5" → "Opus", "GPT-6.3-Astra" → "GPT-6.3": the version is in the menu.
pub(crate) fn model_family(name: &str) -> &str {
    if name.starts_with("GPT-") {
        return name
            .rsplit_once('-')
            .map_or(name, |(family, _)| match family {
                "GPT" => name,
                family => family,
            });
    }
    name.split_once(' ').map_or(name, |(family, _)| family)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::composer::{AgentTarget, EditorContext};

    #[test]
    fn codex_effort_labels_use_the_ui_language_even_without_a_catalog() {
        for (id, short) in [("ultra", tr("Ultra")), ("persistent", tr("Persistent"))] {
            let option = EffortOption {
                id: id.into(),
                name: "CLI label".into(),
            };
            assert_eq!(effort_short(id, &[]), short);
            assert_eq!(effort_short(id, &[option]), short);
        }
        let custom = EffortOption {
            id: "custom".into(),
            name: "Custom level".into(),
        };
        assert_eq!(effort_short("custom", &[custom]), "Custom level");
    }

    #[test]
    fn the_current_model_is_found_by_the_settings_alias_or_the_resolved_id() {
        let model = |id: &str, name: &str, resolved: Option<&str>, efforts: &[&str]| ModelOption {
            id: id.into(),
            display_name: name.into(),
            description: String::new(),
            resolved: resolved.map(str::to_string),
            efforts: efforts
                .iter()
                .map(|effort| EffortOption {
                    id: effort.to_string(),
                    name: effort.to_string(),
                })
                .collect(),
            disabled: false,
            supports_auto_mode: false,
        };
        let models = vec![
            model(
                "default",
                "Default (recommended)",
                Some("claude-opus-5-5"),
                &["low", "max"],
            ),
            model("opus", "Opus 5.5", Some("claude-opus-5-5"), &["low", "max"]),
            model("claude-opus-4-8", "Opus 4.8", None, &["low"]),
        ];
        let found = |reported, preferred| {
            find_model(&models, reported, preferred).map(|model| model.id.as_str())
        };
        // A draft holds the settings' alias: its effort levels show before the start.
        assert_eq!(found(Some("opus"), Some("opus")), Some("opus"));
        // A running session reports the resolved id: the settings' alias wins among those
        // resolving to it, else the first.
        assert_eq!(found(Some("claude-opus-5-5"), Some("opus")), Some("opus"));
        assert_eq!(found(Some("claude-opus-5-5"), None), Some("default"));
        assert_eq!(
            found(Some("claude-opus-4-8"), Some("opus")),
            Some("claude-opus-4-8")
        );
        assert_eq!(found(None, None), Some("default"));
        // Gemini's base id from the settings.
        let gemini = [model(
            "gemini-4-neon",
            "Gemini 4 Neon",
            None,
            &["low", "xhigh"],
        )];
        let neon = find_model(&gemini, Some("gemini-4-neon"), Some("gemini-4-neon"));
        assert!(neon.is_some_and(|model| !model.efforts.is_empty()));
        // Gemini draft without an explicit setting falls back to its remembered default model.
        let remembered = find_model(&gemini, None, Some("gemini-4-neon"));
        assert_eq!(
            remembered.map(|model| model.id.as_str()),
            Some("gemini-4-neon")
        );
        assert!(remembered.is_some_and(|model| !model.efforts.is_empty()));
    }

    #[test]
    fn a_message_for_a_subagent_names_it_for_send_message() {
        let mut agent = AgentTarget {
            description: "Find the tests".into(),
            agent_id: Some("a928daf3b62218c72".into()),
            waits: false,
        };
        let message = agent.message("Skip the slow ones");
        assert!(message.contains("«Find the tests»"));
        assert!(message.contains("agent id a928daf3b62218c72"));
        assert!(message.contains("SendMessage"));
        assert!(message.ends_with("\n\nSkip the slow ones"));
        // Before the CLI reports the id: the description only.
        agent.agent_id = None;
        assert!(!agent.message("x").contains("agent id"));
    }

    #[test]
    fn the_editor_context_becomes_a_mention() {
        let context = |lines| EditorContext {
            path: "src/main.rs".into(),
            lines,
        };
        assert_eq!(context(None).mention(), "@src/main.rs");
        assert_eq!(context(Some((12, 12))).mention(), "@src/main.rs#L12");
        assert_eq!(context(Some((12, 20))).mention(), "@src/main.rs#L12-20");
        assert_eq!(context(Some((12, 20))).label(), "main.rs:12–20");
        let spaced = EditorContext {
            path: "my docs/a b.md".into(),
            lines: None,
        };
        assert_eq!(spaced.mention(), "@\"my docs/a b.md\"");
    }

    #[test]
    fn model_ids_read_as_names() {
        assert_eq!(model_label("claude-opus-5-5"), "Opus 5.5");
        assert_eq!(model_label("claude-haiku-4-5-20251001"), "Haiku 4.5");
        assert_eq!(model_label("claude-sonnet-5"), "Sonnet 5");
        assert_eq!(model_label("gemini-4-neon"), "Gemini 4 Neon");
        assert_eq!(model_label("gemini-4-hydrogen"), "Gemini 4 Hydrogen");
        assert_eq!(model_label("opus"), "Opus");
        assert_eq!(model_label("gpt-6.3-astra"), "GPT-6.3-Astra");
        assert_eq!(model_label("gpt-6.3-mini"), "GPT-6.3-Mini");
    }

    fn sample_modes() -> Vec<ModeOption> {
        vec![
            ModeOption {
                id: "default".into(),
                name: "Ask before edits".into(),
                description: String::new(),
                role: ModeRole::Default,
            },
            ModeOption {
                id: "acceptEdits".into(),
                name: "Accept edits".into(),
                description: String::new(),
                role: ModeRole::AcceptEdits,
            },
            ModeOption {
                id: "plan".into(),
                name: "Plan mode".into(),
                description: String::new(),
                role: ModeRole::Plan,
            },
            ModeOption {
                id: "dontAsk".into(),
                name: "Allowed only".into(),
                description: String::new(),
                role: ModeRole::DontAsk,
            },
            ModeOption {
                id: "auto".into(),
                name: "Auto mode".into(),
                description: String::new(),
                role: ModeRole::Auto,
            },
            ModeOption {
                id: "bypassPermissions".into(),
                name: "Bypass permissions".into(),
                description: String::new(),
                role: ModeRole::BypassPermissions,
            },
        ]
    }

    #[test]
    fn modes_cycle_like_the_cli() {
        let modes = sample_modes();
        assert_eq!(
            next_mode(&modes, "default", false).as_deref(),
            Some("acceptEdits")
        );
        assert_eq!(
            next_mode(&modes, "acceptEdits", false).as_deref(),
            Some("plan")
        );
        assert_eq!(next_mode(&modes, "plan", false).as_deref(), Some("default"));
        assert_eq!(next_mode(&modes, "plan", true).as_deref(), Some("auto"));
        assert_eq!(next_mode(&modes, "auto", true).as_deref(), Some("default"));
        assert_eq!(
            next_mode(&modes, "dontAsk", true).as_deref(),
            Some("default")
        );
        // ⇧⇥ never lands in Bypass permissions; from it, back to asking.
        assert_eq!(
            next_mode(&modes, "bypassPermissions", true).as_deref(),
            Some("default")
        );
    }

    #[test]
    fn the_picker_offers_auto_where_the_model_has_it_and_bypass_last() {
        let modes = sample_modes();
        fn ids(list: Vec<&ModeOption>) -> Vec<&str> {
            list.into_iter().map(|m| m.id.as_str()).collect()
        }
        assert_eq!(
            ids(menu_modes(&modes, "default", true)),
            [
                "default",
                "acceptEdits",
                "plan",
                "dontAsk",
                "auto",
                "bypassPermissions"
            ]
        );
        assert_eq!(
            ids(menu_modes(&modes, "default", false)),
            [
                "default",
                "acceptEdits",
                "plan",
                "dontAsk",
                "bypassPermissions"
            ]
        );
        // A session already in a mode shows it, checked.
        assert!(ids(menu_modes(&modes, "auto", false)).contains(&"auto"));
    }

    #[test]
    fn reported_default_uses_the_short_name_for_a_resolved_id() {
        let model = ModelOption {
            id: "default".into(),
            display_name: "Default".into(),
            description: "Opus · recommended".into(),
            resolved: Some("claude-opus".into()),
            efforts: Vec::new(),
            disabled: false,
            supports_auto_mode: false,
        };
        assert_eq!(
            reported_model_name(&[model], "claude-opus").as_str(),
            "Opus"
        );
        assert_eq!(reported_model_name(&[], "claude-haiku").as_str(), "Haiku");
    }

    #[test]
    fn the_default_model_is_named_after_the_one_behind_it() {
        let default = |name: &str, description: &str| {
            option_name(&ModelOption {
                id: "default".into(),
                display_name: name.into(),
                description: description.into(),
                resolved: None,
                efforts: Vec::new(),
                disabled: false,
                supports_auto_mode: false,
            })
        };
        assert_eq!(default("Default (Opus 5.5)", "Recommended"), "Opus 5.5");
        assert_eq!(
            default("Default (recommended)", "Opus 5.5 · Most capable"),
            "Opus 5.5"
        );
        assert_eq!(default("Default", ""), "Default");
    }

    #[test]
    fn a_narrow_field_names_the_models_family() {
        assert_eq!(model_family("Opus 5.5"), "Opus");
        assert_eq!(model_family("Gemini 4 Neon"), "Gemini");
        assert_eq!(model_family("GPT-6.3-Astra"), "GPT-6.3");
        assert_eq!(model_family("GPT-6"), "GPT-6");
        assert_eq!(model_family("Sonnet"), "Sonnet");
    }
}
