use crate::model::log::view::LogColumns;

impl LogColumns {
    /// The columns of a log `width` wide; `tree` — the user wants the tree of branches. What matters least goes first:
    /// the authors, the tree, then the details.
    pub(crate) fn of(width: f32, tree: bool) -> Self {
        let share = |least: f32, part: f32| (width * part).max(least).floor();
        let shown = |tree_width: f32| if tree { tree_width } else { 0. };
        let (tree_width, details, author, date) = match width {
            w if w > 1080. => {
                let part = if tree { 0.31 } else { 0.34 };
                (shown(192.), share(260., part), 112., 96.)
            }
            w if w > 900. => (shown(170.), share(250., 0.27), 96., 88.),
            w if w > 760. => (shown(160.), share(216., 0.31), 0., 92.),
            w if w > 660. => (0., 232., 0., 92.),
            w if w > 540. => (0., 190., 0., 92.),
            _ => (0., 0., 0., 92.),
        };
        Self {
            tree: tree_width,
            details,
            author,
            date,
            search: if width > 900. { 190. } else { 130. },
            arrows: width > 900.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrower_log_loses_the_authors_then_the_tree_then_the_details() {
        let wide = LogColumns::of(1300., true);
        assert_eq!((wide.tree, wide.author, wide.arrows), (192., 112., true));
        assert_eq!(wide.details, 403.);
        let middle = LogColumns::of(1000., true);
        assert_eq!((middle.tree, middle.details), (170., 270.));
        let narrow = LogColumns::of(850., true);
        assert_eq!((narrow.tree, narrow.author), (160., 0.));
        assert!(!narrow.arrows);
        let narrower = LogColumns::of(700., true);
        assert_eq!((narrower.tree, narrower.details), (0., 232.));
        assert_eq!(LogColumns::of(570., true).details, 190.);
        assert_eq!(LogColumns::of(500., true).details, 0.);
    }

    #[test]
    fn without_the_tree_the_details_take_more() {
        let log = LogColumns::of(1200., false);
        assert_eq!((log.tree, log.details), (0., 408.));
    }

    #[test]
    fn the_commits_always_have_room() {
        for width in (420..2000).step_by(10) {
            let log = LogColumns::of(width as f32, true);
            let left = width as f32 - log.tree - log.details;
            assert!(left > 345., "{left} at {width}");
        }
    }
}
