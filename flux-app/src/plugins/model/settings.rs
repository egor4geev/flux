//! Settings rows, record defaults, agent choices, validation and updates from plugins.

mod enums {
    pub(super) mod setting_row;
}
mod implementations {
    pub(super) mod agent_options;
    pub(super) mod records;
    pub(super) mod rows;
    pub(super) mod validation;
    pub(super) mod values;
}

pub(in crate::plugins) use enums::setting_row::SettingRow;
pub(in crate::plugins) use implementations::agent_options::agent_options;
pub(in crate::plugins) use implementations::records::{record_rows, record_title, record_value};
pub(in crate::plugins) use implementations::rows::setting_rows;
pub(in crate::plugins) use implementations::validation::{parse_integer, read_error, save_error};
pub(crate) use implementations::values::set_from_plugin;
pub(in crate::plugins) use implementations::values::stored_value;
