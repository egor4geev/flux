//! The models and slash commands of the CLI's JSON.

use serde_json::Value;

use crate::model::types::{Effort, ModelOption, SlashCommand};

pub fn model_from_json(value: &Value) -> Option<ModelOption> {
    Some(ModelOption {
        id: value["value"].as_str()?.to_string(),
        display_name: value["displayName"]
            .as_str()
            .or_else(|| value["value"].as_str())?
            .to_string(),
        description: value["description"].as_str().unwrap_or("").to_string(),
        resolved: value["resolvedModel"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map(str::to_string),
        efforts: value["supportedEffortLevels"]
            .as_array()
            .map(|levels| {
                levels
                    .iter()
                    .filter_map(|level| Some(Effort::from_wire(level.as_str()?)?.to_option()))
                    .collect()
            })
            .unwrap_or_default(),
        disabled: value["disabled"].as_bool().unwrap_or(false),
        supports_auto_mode: value["supportsAutoMode"].as_bool().unwrap_or(false),
    })
}

pub fn command_from_json(value: &Value) -> Option<SlashCommand> {
    Some(SlashCommand {
        name: value["name"].as_str()?.to_string(),
        description: value["description"].as_str().unwrap_or("").to_string(),
        argument_hint: value["argumentHint"]
            .as_str()
            .filter(|hint| !hint.is_empty())
            .map(str::to_string),
        aliases: value["aliases"]
            .as_array()
            .map(|aliases| {
                aliases
                    .iter()
                    .filter_map(|alias| Some(alias.as_str()?.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        builtin: value["builtin"].as_bool().unwrap_or(false),
    })
}
