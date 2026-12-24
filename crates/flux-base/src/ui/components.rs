//! Design system components (wiki: "Design System"): islands and popovers on glass, icon buttons
//! and toggles, shortcut keys, badges, section labels, hover tooltips. Colors are theme tokens
//! ([`UiColors`](crate::theme::UiColors)); sizes are the constants below and gpui's spacing scale (4 px step: `p_1` = 4 px,
//! `p_2` = 8 px, `gap_3` = 12 px).

/// The enums, one per file.
mod enums {
    pub(super) mod check_state;
    pub(super) mod notice_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod bottom_island_height;
    pub(super) mod copied;
    pub(super) mod dragged_bottom_island_edge;
    pub(super) mod dragged_left_island_edge;
    pub(super) mod left_island_width;
    pub(super) mod metrics;
    pub(super) mod right_island_width;
    pub(super) mod segments;
    pub(super) mod tooltip;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod bottom_island_height;
    pub(super) mod buttons;
    pub(super) mod check_marks;
    pub(super) mod check_state;
    pub(super) mod copied;
    pub(super) mod dragged_bottom_island_edge;
    pub(super) mod dragged_left_island_edge;
    pub(super) mod focus_rings;
    pub(super) mod labels;
    pub(super) mod left_island_width;
    pub(super) mod list_rows;
    pub(super) mod metrics;
    pub(super) mod notice_kind;
    pub(super) mod right_island_width;
    pub(super) mod segments;
    pub(super) mod shortcuts;
    pub(super) mod sizes;
    pub(super) mod statuses;
    pub(super) mod surfaces;
    pub(super) mod tooltip;
    pub(super) mod window_style;
}

pub use enums::check_state::CheckState;
pub use enums::notice_kind::NoticeKind;
pub use implementations::buttons::UNAVAILABLE_OPACITY;
pub use implementations::buttons::available;
pub use implementations::buttons::busy_button;
pub use implementations::buttons::copy_button;
pub use implementations::buttons::copy_text_button;
pub use implementations::buttons::danger_button;
pub use implementations::buttons::icon_button;
pub use implementations::buttons::icon_button_plugin;
pub use implementations::buttons::primary_button;
pub use implementations::buttons::pulse_dot;
pub use implementations::buttons::quiet_button;
pub use implementations::buttons::switch;
pub use implementations::buttons::text_button;
pub use implementations::buttons::text_icon_button;
pub use implementations::buttons::toggle_button;
pub use implementations::buttons::toggle_button_at;
pub use implementations::check_marks::checkbox;
pub use implementations::check_marks::radio;
pub use implementations::check_marks::small_checkbox;
pub use implementations::copied::COPIED_FOR;
pub use implementations::focus_rings::focus_field;
pub use implementations::focus_rings::focus_halo;
pub use implementations::focus_rings::focus_ring_at;
pub use implementations::labels::badge;
pub use implementations::labels::divider;
pub use implementations::labels::hint_bar;
pub use implementations::labels::section_label;
pub use implementations::labels::tooltip;
pub use implementations::list_rows::list_row;
pub use implementations::metrics::metrics;
pub use implementations::segments::icon_segment;
pub use implementations::shortcuts::action_binding;
pub use implementations::shortcuts::keycap;
pub use implementations::shortcuts::keys;
pub use implementations::shortcuts::shortcut_for;
pub use implementations::shortcuts::shortcut_in;
pub use implementations::shortcuts::shortcut_label;
pub use implementations::shortcuts::window_bindings;
pub use implementations::sizes::GAP;
pub use implementations::sizes::ICON_BUTTON_SIZE;
pub use implementations::sizes::RADIUS_LG;
pub use implementations::sizes::RADIUS_MD;
pub use implementations::sizes::RADIUS_POPUP;
pub use implementations::sizes::RADIUS_SM;
pub use implementations::sizes::RADIUS_XL;
pub use implementations::sizes::RADIUS_XS;
pub use implementations::sizes::STATUS_BAR_HEIGHT;
pub use implementations::sizes::TITLE_BAR_HEIGHT;
pub use implementations::sizes::dialog_height;
pub use implementations::statuses::empty_state;
pub use implementations::statuses::meter;
pub use implementations::statuses::notice;
pub use implementations::statuses::notice_with;
pub use implementations::statuses::skeleton;
pub use implementations::statuses::tag;
pub use implementations::surfaces::frame_glow;
pub use implementations::surfaces::island;
pub use implementations::surfaces::island_shadow;
pub use implementations::surfaces::modal_backdrop;
pub use implementations::surfaces::popover;
pub use implementations::surfaces::popover_shadow;
pub use implementations::surfaces::sheen;
pub use implementations::surfaces::window;
pub use implementations::surfaces::window_backdrop;
pub use implementations::window_style::apply_window_style;
pub use implementations::window_style::bottom_island_resize_handle;
pub use implementations::window_style::island_gap;
pub use implementations::window_style::keep_focus;
pub use implementations::window_style::left_island_resize_handle;
pub use implementations::window_style::resize_handle_center;
pub use implementations::window_style::set_style;
pub use implementations::window_style::style;
pub use structs::bottom_island_height::BottomIslandHeight;
pub use structs::copied::Copied;
pub use structs::dragged_bottom_island_edge::DraggedBottomIslandEdge;
pub use structs::dragged_left_island_edge::DraggedLeftIslandEdge;
pub use structs::left_island_width::LeftIslandWidth;
pub use structs::metrics::Metrics;
pub use structs::right_island_width::RightIslandWidth;
pub use structs::segments::Segments;

use structs::tooltip::Tooltip;
