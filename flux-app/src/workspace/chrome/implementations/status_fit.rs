//! What the status bar shows, from left to right, and what a narrow window leaves out.

/// The items at the left end, before the message or the path of what is open.
pub(in crate::workspace::chrome) const LEFT: [&str; 4] = ["branch", "problems", "server", "debug"];

/// The items at the right end. "plugins" is the items of all the plugins.
pub(in crate::workspace::chrome) const RIGHT: [&str; 11] = [
    "region",
    "agents",
    "limits",
    "plugins",
    "memory",
    "position",
    "indent",
    "encoding",
    "line_ending",
    "language",
    "membership",
];

/// Whether a window `width` wide has room for the item `id`: the ones worth less go first. The
/// notifications stay in any.
pub(in crate::workspace::chrome) fn has_room(id: &str, width: f32) -> bool {
    let from = match id {
        // It is pleasant, not useful: the first to go.
        "membership" => 1100.,
        "encoding" | "line_ending" | "indent" => 1050.,
        "region" => 960.,
        "server" => 900.,
        "plugins" => 860.,
        "memory" => 800.,
        "debug" => 760.,
        "limits" => 720.,
        "agents" | "branch" => 660.,
        "language" => 600.,
        "position" => 480.,
        _ => 0.,
    };
    width >= from
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::settings::status_items;

    #[test]
    fn every_item_of_the_settings_has_its_place() {
        for item in status_items() {
            assert!(
                LEFT.contains(&item.id) || RIGHT.contains(&item.id) || item.id == "notifications",
                "{}",
                item.id
            );
        }
    }

    #[test]
    fn a_narrow_window_keeps_what_matters() {
        let kept = |width: f32| {
            LEFT.iter()
                .chain(&RIGHT)
                .copied()
                .filter(|id| has_room(id, width))
                .collect::<Vec<_>>()
        };
        assert_eq!(kept(1240.).len(), LEFT.len() + RIGHT.len());
        assert_eq!(
            kept(740.),
            [
                "branch", "problems", "agents", "limits", "position", "language"
            ]
        );
        // The status in Flux gives way before anything about the file does.
        assert!(!has_room("membership", 1099.));
        for id in ["position", "encoding", "indent", "line_ending", "language"] {
            assert!(has_room(id, 1099.), "{id}");
        }
        assert_eq!(kept(400.), ["problems"]);
        assert!(has_room("notifications", 300.));
    }
}
