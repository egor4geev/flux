//! How the project's state and the saved contexts write where a tab stands. The center isn't
//! written, and neither is a tab out of sight: a window without side areas is saved as 0.9.0 saved
//! it, and 0.9.0 opens the tabs of the side areas in its only one. A pinned tab says so; one that
//! isn't is written as before.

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
pub(in crate::project) fn put_place(tab: &mut Value, area: TabArea, shown: bool, pinned: bool) {
    if area != TabArea::Center {
        tab["area"] = json!(area_name(area));
    }
    if shown {
        tab["shown"] = json!(true);
    }
    if pinned {
        tab["pinned"] = json!(true);
    }
}

/// A tab's place from its entry: its area, whether it is in sight there, whether it is pinned.
pub(in crate::project) fn parse_place(tab: &Value) -> (TabArea, bool, bool) {
    (
        parse_area(&tab["area"]),
        tab["shown"].as_bool().unwrap_or(false),
        tab["pinned"].as_bool().unwrap_or(false),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_tab_is_written_as_in_0_9_and_a_pin_comes_back() {
        let mut plain = json!({});
        put_place(&mut plain, TabArea::Center, false, false);
        assert_eq!(plain, json!({}));
        assert_eq!(parse_place(&plain), (TabArea::Center, false, false));
        let mut pinned = json!({});
        put_place(&mut pinned, TabArea::Left, true, true);
        assert_eq!(parse_place(&pinned), (TabArea::Left, true, true));
        // Something else in its place is no pin.
        assert_eq!(
            parse_place(&json!({ "pinned": "yes" })),
            (TabArea::Center, false, false)
        );
    }
}
