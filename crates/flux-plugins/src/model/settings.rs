//! Settings rows, record defaults, agent choices, validation and updates from plugins.

mod enums {
    pub(super) mod setting_row;
}
mod structs {
    pub(super) mod kept_secrets;
}
mod implementations {
    pub(super) mod agent_options;
    pub(super) mod kept_secrets;
    pub(super) mod plugin_params;
    pub(super) mod record_edits;
    pub(super) mod records;
    pub(super) mod rows;
    pub(super) mod validation;
    pub(super) mod values;
}

pub(crate) use enums::setting_row::SettingRow;
pub(crate) use implementations::agent_options::agent_options;
pub(crate) use implementations::kept_secrets::{keep_secret, look_for_secrets};
pub use implementations::plugin_params::plugin_params;
pub(crate) use implementations::plugin_params::{
    choose, save_setting, setting_id, told, tools_heading,
};
pub(crate) use implementations::record_edits::{is_empty, moved, with_field, with_new, without};
pub(crate) use implementations::records::{record_rows, record_title, record_value};
pub(crate) use implementations::rows::setting_rows;
pub(crate) use implementations::validation::{parse_integer, read_error, save_error};
pub(crate) use implementations::values::set_from_plugin;
pub(crate) use implementations::values::stored_value;
pub(crate) use structs::kept_secrets::KeptSecrets;
