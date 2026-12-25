//! What the pages Appearance, Landscape, Interface and Panels of Settings are made of: the parameters of each
//! (`<page>_params`), its view and what it draws itself — the small workspace, the cards of schemes and
//! scenes, the swatches, the list of fonts, the window with the tools and the indicators.
//!
//! The parameters are read all over Settings (the search, the changed ones) in every frame, and while
//! the window's `Workspace` is busy with its own update: they come from the settings and the plugins'
//! list alone.

/// The enums, one per file.
mod enums {
    pub(super) mod desk_drop;
    pub(super) mod font_kind;
    pub(super) mod tool_step;
}
/// The structs, one per file.
mod structs {
    pub(super) mod appearance_view;
    pub(super) mod desk;
    pub(super) mod desk_mark;
    pub(super) mod font_button;
    pub(super) mod font_list;
    pub(super) mod interface_view;
    pub(super) mod landscape_view;
    pub(super) mod open_fonts;
    pub(super) mod panels_view;
    pub(super) mod scheme_cards;
    pub(super) mod send_to;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod accent;
    pub(super) mod appearance_params;
    pub(super) mod appearance_view;
    pub(super) mod choice_cards;
    pub(super) mod desk;
    mod desk_mark;
    mod font_kind;
    mod font_list;
    pub(super) mod installed_fonts;
    pub(super) mod interface_params;
    pub(super) mod interface_view;
    pub(super) mod landscape_params;
    pub(super) mod landscape_view;
    pub(super) mod miniature;
    pub(super) mod panels_params;
    pub(super) mod panels_view;
    mod scheme_cards;
    pub(super) mod tool_steps;
}

pub(super) use implementations::accent::OWN_COLOR;
pub(super) use implementations::appearance_params::appearance_extras;
pub(crate) use implementations::appearance_params::appearance_params;
pub(crate) use implementations::interface_params::interface_params;
pub(super) use implementations::landscape_params::landscape_params;
pub(crate) use implementations::landscape_view::{landscape_param, small_scene_cards};
pub(crate) use implementations::panels_params::opening_params;
pub(super) use implementations::panels_params::panels_params;
pub(super) use structs::appearance_view::AppearanceView;
pub(super) use structs::interface_view::InterfaceView;
pub(super) use structs::landscape_view::LandscapeView;
pub(super) use structs::panels_view::PanelsView;
pub(crate) use structs::scheme_cards::SchemeCards;

use enums::desk_drop::DeskDrop;
use enums::font_kind::FontKind;
use enums::tool_step::ToolStep;
use implementations::choice_cards::{CARD_RADIUS, choice_card};
use implementations::miniature::miniature;
use structs::appearance_view::LeadTo;
use structs::desk::Desk;
use structs::desk_mark::DeskMark;
use structs::font_button::FontButton;
use structs::font_list::FontList;
use structs::open_fonts::OpenFonts;
use structs::send_to::SendTo;
