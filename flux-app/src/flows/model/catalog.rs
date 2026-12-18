//! Unified block catalog, node instantiation factories, and plugin JSON-schema parameter loader
//! for the Automations visual builder (ADR-045, Part 3b).
//!
//! Shared between the left sidebar "Blocks" tab, the `+ Block` / mid-wire `+` block picker modal,
//! and the node Inspector (which reads plugin `tools/*.json` and trigger settings schemas).

/// The enums, one per file.
mod enums {
    pub(super) mod catalog_template;
    pub(super) mod schema_value_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod catalog_item;
    pub(super) mod plugin_trigger_choice;
    pub(super) mod schema_property;
    pub(super) mod trigger_target;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod blocks;
    mod catalog_template;
    pub(super) mod plugins;
    pub(super) mod schemas;
}

pub(crate) use enums::catalog_template::CatalogTemplate;
pub(crate) use enums::schema_value_kind::SchemaValueKind;
pub(crate) use implementations::blocks::collect_block_catalog;
use implementations::plugins::default_protected;
pub(crate) use implementations::plugins::{
    default_action_templates, installed_plugin_entries, plugin_display_name,
    plugin_trigger_choices, tool_target_arg, trigger_target,
};
use implementations::schemas::default_tool_arguments;
pub(crate) use implementations::schemas::{
    load_tool_schema_properties, load_trigger_payload_properties, load_trigger_schema_properties,
    parse_json_schema_properties,
};
pub(crate) use structs::catalog_item::CatalogItem;
pub(crate) use structs::plugin_trigger_choice::PluginTriggerChoice;
pub(crate) use structs::schema_property::SchemaProperty;
pub(crate) use structs::trigger_target::TriggerTarget;
