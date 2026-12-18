//! The base of the interface: the design system (theme, motion, icons, `ui` components), text inputs, lists, dialogs,
//! menus, notifications, settings and keys, Markdown, and the registries other domains read (coding agents, what
//! plugins contribute, link patterns, the country check). It becomes the crate every other one builds on (release
//! 0.9.0, step 3), so it must not import another domain.

pub(crate) mod agent_registry;
pub(crate) mod badge;
pub(crate) mod selection;

pub(crate) mod context_menu;
pub(crate) mod contributions;
pub(crate) mod dialog;
pub(crate) mod display;
pub(crate) mod find_bar;
pub(crate) mod icon_themes;
pub(crate) mod icons;
pub(crate) mod input;
pub(crate) mod input_dialog;
pub(crate) mod keymap;
pub(crate) mod markdown;
pub(crate) mod motion;
pub(crate) mod notification_center;
pub(crate) mod notifications;
pub(crate) mod picker;

pub(crate) mod links;
pub(crate) mod popup;
pub(crate) mod prompt_input;
pub(crate) mod region_guard;
pub(crate) mod settings;
pub(crate) mod settings_file;
pub(crate) mod tab_strip;
pub(crate) mod theme;
pub(crate) mod ui;
pub(crate) mod ui_scale;
