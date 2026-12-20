//! The base of the interface: the design system (theme, motion, icons, `ui` components), text inputs, lists, dialogs,
//! menus, notifications, settings and keys, Markdown, and the registries other domains read (coding agents, what
//! plugins contribute, link patterns, the country check). It becomes the crate every other one builds on (release
//! 0.9.0, step 3), so it must not import another domain.
//!
//! By layers: what other domains get (`api`), state and decisions without a window (`model`), the design system's
//! components and views (`ui`), the settings file on disk, system motion preferences, country checks and scenario URL
//! recording (`services`).

/// What other domains get: events, Markdown's parts, themes and icon sets to choose, a list's delegate.
pub(crate) mod api;
/// State and decisions: settings, theme, icons, keys, contributions, registries, notifications, the country check,
/// Markdown parsing, highlighting and search, the prompt field's text and geometry, animation curves and timing,
/// text selection and copying.
mod model {
    pub(crate) mod agent_registry;
    pub(crate) mod badge;
    pub(crate) mod contributions;
    pub(crate) mod display;
    pub(crate) mod icon_themes;
    pub(crate) mod icons;
    pub(crate) mod keymap;
    pub(crate) mod links;
    pub(crate) mod markdown;
    pub(crate) mod motion;
    pub(crate) mod notification_center;
    pub(crate) mod prompt_input;
    pub(crate) mod region_guard;
    pub(crate) mod selection;
    pub(crate) mod settings;
    pub(crate) mod theme;
    pub(crate) mod ui_scale;
}
/// Views and elements: the components, motion, dialogs, inputs, lists, menus, notifications, Markdown, selection,
/// the country check notification, clickable links and their tooltips.
mod ui {
    pub(crate) mod components;
    pub(crate) mod context_menu;
    pub(crate) mod dialog;
    pub(crate) mod find_bar;
    pub(crate) mod input;
    pub(crate) mod input_dialog;
    pub(crate) mod links;
    pub(crate) mod markdown;
    pub(crate) mod motion;
    pub(crate) mod notifications;
    pub(crate) mod picker;
    pub(crate) mod popup;
    pub(crate) mod prompt_input;
    pub(crate) mod region_guard;
    pub(crate) mod selection;
    pub(crate) mod tab_strip;
}
/// Reading and watching the settings file, system motion preferences and the scenario speed override,
/// country checks, network interfaces, system country names, agent processes and scenario URL recording.
mod services {
    #[cfg(feature = "scenario")]
    pub(crate) mod links;
    pub(crate) mod motion;
    pub(crate) mod region_guard;
    pub(crate) mod settings_file;
}

pub(crate) use model::{
    agent_registry, badge, contributions, display, icon_themes, icons, keymap, notification_center,
    settings, theme, ui_scale,
};
pub(crate) use services::settings_file;
pub(crate) use ui::{
    components, context_menu, dialog, find_bar, input, input_dialog, notifications, picker, popup,
    tab_strip,
};

/// Markdown at its original path, from parsing to drawing.
pub(crate) mod markdown {
    pub(crate) use super::api::{Align, CodeBlock, Table};
    pub(crate) use super::model::markdown::{
        Block, Span, Tag, block_texts, entity, fence_start, heading_level, highlight,
        highlight_code, indent_width, is_fence_end, is_rule, is_web_link, join_lines, link,
        link_target, list_marker, markup, occurrences, parse, parse_inline, parse_inline_document,
        plain, scopes, strip_indent, table_cells, table_separator, tag_at, tidy,
    };
    pub(crate) use super::ui::markdown::{
        Marks, chat_code_block, column_fits, render, render_selectable, render_with_selection,
        styled_parts, table_frame,
    };
}

/// The prompt field and its styling at the original path.
pub(crate) mod prompt_input {
    pub(crate) use super::api::{Markup, PromptInputEvent};
    pub(crate) use super::model::prompt_input::conceal::Span;
    pub(crate) use super::model::prompt_input::field::{Look, Styling};
    pub(crate) use super::ui::prompt_input::{
        Copy, Cut, MenuAccept, MenuDismiss, MenuNext, MenuPrevious, Paste, PromptInput, SelectAll,
        init,
    };
}

/// Motion at the original path, from the curves to animated elements.
pub(crate) mod motion {
    pub(crate) use super::api::Easing;
    pub(crate) use super::model::motion::{
        Animatable, BOUNCE, Curve, EXIT, FADE, POP, SCROLL, SLIDE, SMOOTH, apply, enabled, lerp,
        mix, progress, reduce_motion, running, stagger,
    };
    pub(crate) use super::ui::motion::{
        Appear, Disclosure, Leaving, Transition, TransitionExt, UNFOLD_DROP, animate, glide_height,
        inert, leaving_from, leaving_style, press, unfold_style,
    };
}

/// Country checks at their original path.
pub(crate) mod region_guard {
    pub(crate) use super::api::{Gate, RegionEvent};
    #[cfg(feature = "scenario")]
    pub(crate) use super::model::region_guard::simulate;
    #[cfg(test)]
    pub(crate) use super::model::region_guard::{Check, Failure};
    pub(crate) use super::model::region_guard::{
        CheckCountry, Refusal, Verdict, check_again, country_label, flag, gate_for, global, init,
        note_working_for, stop_flag_for, verdict, verdict_for, wait_for, when_allowed_for,
    };
    pub(crate) use super::services::region_guard::country_name;
    pub(crate) use super::ui::region_guard::notification_for;
}

/// Message selection at its original path.
pub(crate) mod selection {
    pub(crate) use super::api::Joint;
    pub(crate) use super::model::selection::{Drawn, Point, Selection, prune, text_at, word_at};
    pub(crate) use super::ui::selection::{
        Collect, actions, drag_listener, in_text_rows, init, mouse_down, point_at,
    };
}

/// Link patterns, clickable text and tooltips at the original path.
pub(crate) mod links {
    pub(crate) use super::model::links::{
        Link, Target, activate, describe, find, forget, plugin_targets, request_tooltip,
        set_patterns, web_links,
    };
    pub(crate) use super::ui::links::{
        clickable_text, clickable_text_laid, link_runs, linked_plain, open_url, store_of,
        tooltip_view, url_tooltip,
    };
}
