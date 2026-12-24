//! What stays in a narrow panel: what is also in a menu or on a key gives way to the tabs and the query.

/// The header has room for the panel's name beside its icon.
pub fn shows_name(header: f32) -> bool {
    header >= 460.
}

/// The header has room for the buttons that split: they are in the terminal's menu too.
pub fn shows_splits(header: f32) -> bool {
    header >= 340.
}

/// The search row has room for the arrows: ↵ and ⇧↵ do the same.
pub fn shows_steps(pane: f32) -> bool {
    pane >= 350.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_panel_keeps_the_tabs_and_the_query() {
        let kept = |width| (shows_name(width), shows_splits(width), shows_steps(width));
        assert_eq!(kept(900.), (true, true, true));
        assert_eq!(kept(400.), (false, true, true));
        assert_eq!(kept(290.), (false, false, false));
    }
}
