use flux_term::GridPoint;

use crate::terminal::ui::links::HoveredLink;

impl HoveredLink {
    pub(in crate::terminal::ui::links) fn contains(&self, point: GridPoint) -> bool {
        self.start <= point && point <= self.end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::api::TerminalLink;

    #[test]
    fn a_hovered_link_spans_its_cells() {
        let hovered = HoveredLink {
            start: GridPoint::new(2, 70),
            end: GridPoint::new(3, 4),
            link: TerminalLink::Url("https://example.com".into()),
        };
        assert!(hovered.contains(GridPoint::new(2, 79)));
        assert!(hovered.contains(GridPoint::new(3, 0)));
        assert!(!hovered.contains(GridPoint::new(3, 5)));
        assert!(!hovered.contains(GridPoint::new(2, 69)));
    }
}
