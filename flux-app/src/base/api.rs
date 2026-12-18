//! What the base hands the other domains: the events of its fields and models, the parts of a
//! parsed Markdown document, themes and icon sets to choose from, and the delegate of a list.

/// The enums, one per file.
mod enums {
    pub(super) mod align;
    pub(super) mod appearance;
    pub(super) mod button_role;
    pub(super) mod easing;
    pub(super) mod gate;
    pub(super) mod input_event;
    pub(super) mod joint;
    pub(super) mod notification_center_event;
    pub(super) mod prompt_input_event;
    pub(super) mod region_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod code_block;
    pub(super) mod group_info;
    pub(super) mod icon_theme_info;
    pub(super) mod markup;
    pub(super) mod table;
    pub(super) mod theme_info;
}
/// The traits, one per file.
mod traits {
    pub(super) mod picker_delegate;
}

pub(crate) use enums::align::Align;
pub(crate) use enums::appearance::Appearance;
pub(crate) use enums::button_role::ButtonRole;
pub(crate) use enums::easing::Easing;
pub(crate) use enums::gate::Gate;
pub(crate) use enums::input_event::InputEvent;
pub(crate) use enums::joint::Joint;
pub(crate) use enums::notification_center_event::NotificationCenterEvent;
pub(crate) use enums::prompt_input_event::PromptInputEvent;
pub(crate) use enums::region_event::RegionEvent;
pub(crate) use structs::code_block::CodeBlock;
pub(crate) use structs::group_info::GroupInfo;
pub(crate) use structs::icon_theme_info::IconThemeInfo;
pub(crate) use structs::markup::Markup;
pub(crate) use structs::table::Table;
pub(crate) use structs::theme_info::ThemeInfo;
pub(crate) use traits::picker_delegate::PickerDelegate;
