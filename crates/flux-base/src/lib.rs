//! The base of the interface: the design system (theme, motion, icons, `ui` components), text inputs, lists, dialogs,
//! menus, notifications, settings and keys, Markdown, and the registries other domains read (coding agents, what
//! plugins contribute, link patterns, the country check). Window-specific effects are supplied by the app.
//!
//! By layers: what other domains get (`api`), state and decisions without a window (`model`), the design system's
//! components and views (`ui`), the settings file on disk, system motion preferences, country checks and scenario URL
//! recording (`services`).

pub mod actions;
/// What other domains get: events, Markdown's parts, themes and icon sets to choose, a list's delegate.
pub mod api;
/// State and decisions: settings, theme, icons, keys, contributions, registries, notifications, the country check,
/// Markdown parsing, highlighting and search, the prompt field's text and geometry, animation curves and timing,
/// text selection and copying.
mod model {
    pub mod agent_registry;
    pub mod badge;
    pub mod contributions;
    pub mod display;
    pub mod i18n;
    pub mod icon_themes;
    pub mod icons;
    pub mod keymap;
    pub mod landscape;
    pub mod links;
    pub mod markdown;
    pub(crate) mod membership;
    pub mod motion;
    pub mod notification_center;
    pub mod params;
    pub mod prompt_input;
    pub mod region_guard;
    mod ru;
    pub mod selection;
    pub mod settings;
    pub mod theme;
    pub mod ui_scale;
    #[cfg(test)]
    pub mod ui_sources;
}
/// Views and elements: the components, motion, dialogs, inputs, lists, menus, notifications, Markdown, selection,
/// the country check notification, clickable links and their tooltips.
mod ui {
    pub mod components;
    pub mod context_menu;
    pub mod dialog;
    pub mod dragged_entry;
    pub mod find_bar;
    pub mod input;
    pub mod input_dialog;
    pub mod landscape;
    pub mod links;
    pub mod markdown;
    pub mod motion;
    pub mod notifications;
    pub mod params;
    pub mod picker;
    pub mod popup;
    pub mod prompt_input;
    pub mod region_guard;
    pub mod selection;
    pub mod sheet;
    pub mod tab_strip;
}
/// System motion preferences and the scenario speed override,
/// country checks, network interfaces, system country names, agent processes and scenario URL recording.
mod services {
    #[cfg(feature = "scenario")]
    pub mod links;
    pub(crate) mod membership;
    pub mod motion;
    pub mod power;
    pub mod region_guard;
    #[cfg(feature = "scenario")]
    pub mod scenario;
    pub mod system_open;
    pub mod telemetry;
}

pub use model::{
    agent_registry, badge, contributions, display, i18n, icon_themes, icons, keymap,
    notification_center, settings, theme, ui_scale,
};

#[cfg(feature = "scenario")]
pub use services::scenario;
pub use services::{power, system_open, telemetry};

pub use ui::dragged_entry::DraggedEntry;

pub use ui::{
    components, context_menu, dialog, find_bar, input, input_dialog, landscape, notifications,
    picker, popup, sheet, tab_strip,
};

/// The parameters of Settings: what they are and the rows that show them.
pub mod params {
    pub use super::model::params::{Choice, Control, Extra, Param, Query, same};
    pub use super::ui::params::{
        FocusNext, FocusPrevious, Item, Line, ParamControl, ParamList, ParamRow, Section, by_keys,
        by_tab, card, column, grid, keyboard, lead_to, link, marked, note, place, reset_button,
    };
}

/// Markdown at its original path, from parsing to drawing.
pub mod markdown {
    pub use super::api::{Align, CodeBlock, Table};
    pub use super::model::markdown::{
        Block, CalloutKind, Needle, Span, Tag, TextColor, block_texts, entity, fence_start,
        has_code, heading_level, highlight, highlight_code, indent_width, is_fence_end, is_rule,
        is_web_link, join_lines, link, link_target, list_marker, markup, occurrences, parse,
        parse_file_link, parse_inline, parse_inline_document, parse_with_breaks, plain,
        plain_first_line, plain_inline, plain_title, scopes, strip_flux_markup, strip_indent,
        table_cells, table_separator, tag_at, task_marker, tidy,
    };
    pub use super::ui::markdown::{
        Marks, page_code_block, render, render_selectable, render_selectable_on,
        render_with_selection, styled_parts,
    };
}

/// The prompt field and its styling at the original path.
pub mod prompt_input {
    pub use super::api::{Markup, PromptInputEvent};
    pub use super::model::prompt_input::conceal::Span;
    pub use super::model::prompt_input::field::{Look, Styling};
    pub use super::ui::prompt_input::{
        Copy, Cut, MenuAccept, MenuDismiss, MenuNext, MenuPrevious, Paste, PromptInput, SelectAll,
        init,
    };
}

/// Motion at the original path, from the curves to animated elements.
pub mod motion {
    pub use super::api::Easing;
    pub use super::model::motion::{
        Animatable, BOUNCE, Curve, EXIT, FADE, POP, SCROLL, SLIDE, SMOOTH, apply, enabled, lerp,
        mix, progress, reduce_motion, running, stagger,
    };
    pub use super::ui::motion::{
        Appear, Disclosure, Leaving, Transition, TransitionExt, UNFOLD_DROP, animate, glide_height,
        inert, leaving_from, leaving_style, press, unfold_style,
    };
}

/// Country checks at their original path.
pub mod region_guard {
    pub use super::api::{Gate, RegionEvent};
    #[cfg(feature = "scenario")]
    pub use super::model::region_guard::simulate;
    pub use super::model::region_guard::{Check, Failure};
    pub use super::model::region_guard::{
        CheckCountry, Refusal, Verdict, check_again, country_label, flag, gate_for, global, init,
        note_working_for, stop_flag_for, verdict, verdict_for, wait_for, when_allowed_for,
    };
    pub use super::services::region_guard::country_name;
    pub use super::ui::region_guard::notification_for;
}

/// Message selection at its original path.
pub mod selection {
    pub use super::api::Joint;
    pub use super::model::selection::{
        Drawn, Point, Selection, match_line, prune, selected_text, set_clip_bottom, text_at,
        text_boxes, word_at,
    };
    pub use super::ui::selection::{Collect, in_text_rows, place_from_end, point_at};
}

/// Link patterns, clickable text and tooltips at the original path.
pub mod links {
    pub use super::model::links::{
        Link, Target, activate, describe, find, forget, plugin_targets, request_tooltip,
        set_patterns, web_links,
    };
    pub use super::ui::links::{
        activate_target, clickable_text, clickable_text_laid, init, init_file_opener, link_runs,
        linked_plain, open_file_link, open_url, store_of, target_tooltip, tooltip_view,
        url_tooltip,
    };
}

/// Offline membership and the two explicit activation steps.
/// Observe `Membership` and use `current` to handle both activation and unlinking.
#[path = "api"]
pub mod membership {
    mod enums {
        pub(super) mod member_role;
        pub(super) mod membership_error;
    }
    mod structs {
        pub(super) mod code_sent;
        pub(super) mod membership;
    }
    pub use super::services::membership::{confirm, current, init, request_code, unlink};
    pub use enums::{member_role::MemberRole, membership_error::MembershipError};
    pub use structs::{code_sent::CodeSent, membership::Membership};
}
