//! How the project's state and the saved contexts write where a tab stands. The center isn't
//! written, and neither is a tab out of sight: a window without side areas is saved as 0.9.0 saved
//! it, and 0.9.0 opens the tabs of the side areas in its only one.

use serde_json::{Value, json};

use crate::project::api::TabArea;

pub(in crate::project) fn area_name(area: TabArea) -> &'static str {
    match area {
        TabArea::Left => "left",
        TabArea::Center => "center",
        TabArea::Right => "right",
    }
}

/// An area by its name; anything else is the center.
pub(in crate::project) fn parse_area(value: &Value) -> TabArea {
    match value.as_str() {
        Some("left") => TabArea::Left,
        Some("right") => TabArea::Right,
        _ => TabArea::Center,
    }
}

/// Adds a tab's place to its entry.
pub(in crate::project) fn put_place(tab: &mut Value, area: TabArea, shown: bool) {
    if area != TabArea::Center {
        tab["area"] = json!(area_name(area));
    }
    if shown {
        tab["shown"] = json!(true);
    }
}

/// A tab's place from its entry: its area, and whether it is in sight there.
pub(in crate::project) fn parse_place(tab: &Value) -> (TabArea, bool) {
    (
        parse_area(&tab["area"]),
        tab["shown"].as_bool().unwrap_or(false),
    )
}
