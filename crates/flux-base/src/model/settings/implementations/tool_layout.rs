use crate::model::settings::{ToolLayout, ToolZone};

impl ToolLayout {
    /// The ids the user placed in `zone`, in their order; some may belong to tools that aren't
    /// there now.
    pub fn zone(&self, zone: ToolZone) -> &[String] {
        match zone {
            ToolZone::LeftTop => &self.left_top,
            ToolZone::LeftBottom => &self.left_bottom,
            ToolZone::RightTop => &self.right_top,
            ToolZone::RightBottom => &self.right_bottom,
            ToolZone::Hidden => &self.hidden,
        }
    }

    pub(in crate::model::settings) fn zone_mut(&mut self, zone: ToolZone) -> &mut Vec<String> {
        match zone {
            ToolZone::LeftTop => &mut self.left_top,
            ToolZone::LeftBottom => &mut self.left_bottom,
            ToolZone::RightTop => &mut self.right_top,
            ToolZone::RightBottom => &mut self.right_bottom,
            ToolZone::Hidden => &mut self.hidden,
        }
    }

    /// Where the user put `id`; `None` — it stands where it does by default.
    pub fn placed(&self, id: &str) -> Option<ToolZone> {
        ToolZone::ALL
            .into_iter()
            .find(|zone| self.zone(*zone).iter().any(|placed| placed == id))
    }

    /// The tools standing in `zone`: of those `available` (each with its default zone, in the
    /// default order), first the ones the user placed there, then those there by default.
    pub fn arrange(&self, zone: ToolZone, available: &[(String, ToolZone)]) -> Vec<String> {
        let placed = self
            .zone(zone)
            .iter()
            .filter(|id| available.iter().any(|(known, _)| known == *id))
            .cloned();
        let by_default = available
            .iter()
            .filter(|(id, default)| *default == zone && self.placed(id).is_none())
            .map(|(id, _)| id.clone());
        placed.chain(by_default).collect()
    }

    /// Moves `id` to `zone`: before the tool `before`, or to the end. The order seen there now
    /// becomes the user's own, so the tools around it keep their places; the ids of tools that
    /// aren't there now stay where they are.
    pub fn place(
        &mut self,
        id: &str,
        zone: ToolZone,
        before: Option<&str>,
        available: &[(String, ToolZone)],
    ) {
        let mut order = self.zone(zone).to_vec();
        for shown in self.arrange(zone, available) {
            if !order.contains(&shown) {
                order.push(shown);
            }
        }
        for zone in ToolZone::ALL {
            self.zone_mut(zone).retain(|placed| placed != id);
        }
        order.retain(|placed| placed != id);
        let index = before
            .and_then(|before| order.iter().position(|placed| placed == before))
            .unwrap_or(order.len());
        order.insert(index, id.to_string());
        *self.zone_mut(zone) = order;
    }

    /// The tools stand as they do by default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools() -> Vec<(String, ToolZone)> {
        [
            ("agents", ToolZone::LeftTop),
            ("project", ToolZone::LeftTop),
            ("commit", ToolZone::LeftTop),
            ("terminal", ToolZone::Hidden),
            ("plugin:notes/main", ToolZone::LeftBottom),
        ]
        .into_iter()
        .map(|(id, zone)| (id.to_string(), zone))
        .collect()
    }

    #[test]
    fn tools_stand_by_default_until_placed() {
        let mut layout = ToolLayout::default();
        let tools = tools();
        assert_eq!(
            layout.arrange(ToolZone::LeftTop, &tools),
            ["agents", "project", "commit"]
        );
        assert!(layout.arrange(ToolZone::RightTop, &tools).is_empty());
        // The neighbours keep their order around the one that came.
        layout.place("terminal", ToolZone::LeftTop, Some("project"), &tools);
        assert_eq!(
            layout.arrange(ToolZone::LeftTop, &tools),
            ["agents", "terminal", "project", "commit"]
        );
        assert!(layout.arrange(ToolZone::Hidden, &tools).is_empty());
        // Within its zone, to another side, away and back.
        layout.place("agents", ToolZone::LeftTop, None, &tools);
        layout.place("project", ToolZone::RightTop, None, &tools);
        layout.place("commit", ToolZone::Hidden, None, &tools);
        assert_eq!(
            layout.arrange(ToolZone::LeftTop, &tools),
            ["terminal", "agents"]
        );
        assert_eq!(layout.arrange(ToolZone::RightTop, &tools), ["project"]);
        assert_eq!(layout.arrange(ToolZone::Hidden, &tools), ["commit"]);
        assert_eq!(layout.placed("commit"), Some(ToolZone::Hidden));
        assert!(!layout.is_default());
    }

    #[test]
    fn a_tool_that_is_away_keeps_its_place() {
        let mut layout = ToolLayout::default();
        let all = tools();
        layout.place(
            "plugin:notes/main",
            ToolZone::LeftTop,
            Some("project"),
            &all,
        );
        // The plugin is turned off: its button goes, the others may move meanwhile.
        let without: Vec<_> = all[..4].to_vec();
        assert_eq!(
            layout.arrange(ToolZone::LeftTop, &without),
            ["agents", "project", "commit"]
        );
        layout.place("commit", ToolZone::LeftTop, Some("agents"), &without);
        // It is back where it was.
        assert_eq!(
            layout.arrange(ToolZone::LeftTop, &all),
            ["commit", "agents", "plugin:notes/main", "project"]
        );
    }
}
