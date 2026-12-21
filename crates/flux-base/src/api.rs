//! What the base hands the other domains: the events of its fields and models, the parts of a
//! parsed Markdown document, themes and icon sets to choose from, and the delegate of a list.

/// The enums, one per file.
mod enums {
    pub(super) mod align;
    pub(super) mod appearance;
    pub(super) mod ask;
    pub(super) mod button_role;
    pub(super) mod easing;
    pub(super) mod gate;
    pub(super) mod input_event;
    pub(super) mod joint;
    pub(super) mod notification_center_event;
    pub(super) mod power_thermal_level;
    pub(super) mod prompt_input_event;
    pub(super) mod region_event;
    pub(super) mod settings_section;
}
/// The structs, one per file.
mod structs {
    pub(super) mod code_block;
    pub(super) mod group_info;
    pub(super) mod icon_theme_info;
    pub(super) mod markup;
    pub(super) mod power_host;
    pub(super) mod table;
    pub(super) mod theme_info;
}
/// The traits, one per file.
mod traits {
    pub(super) mod picker_delegate;
}

pub use enums::align::Align;
pub use enums::appearance::Appearance;
pub use enums::button_role::ButtonRole;
pub use enums::easing::Easing;
pub use enums::gate::Gate;
pub use enums::input_event::InputEvent;
pub use enums::joint::Joint;
pub use enums::notification_center_event::NotificationCenterEvent;
pub use enums::power_thermal_level::PowerThermalLevel;
pub use enums::prompt_input_event::PromptInputEvent;
pub use enums::region_event::RegionEvent;
pub use structs::code_block::CodeBlock;
pub use structs::group_info::GroupInfo;
pub use structs::icon_theme_info::IconThemeInfo;
pub use structs::markup::Markup;
pub use structs::power_host::PowerHost;
pub use structs::table::Table;
pub use structs::theme_info::ThemeInfo;
pub use traits::picker_delegate::PickerDelegate;

pub use enums::ask::Ask;
pub use enums::settings_section::SettingsSection;
