//! How wide the areas are, and whether they fit side by side.

use crate::project::api::AreaWidths;
use crate::workspace::areas::TabArea;

/// The least width of an area: a strip with a tab and a few words of code, a chat's field.
pub(in crate::workspace::areas) const AREA_MIN: f32 = 260.;

/// Whether `count` areas fit side by side in `total`, `gap` apart.
pub(in crate::workspace::areas) fn fits(total: f32, gap: f32, count: usize) -> bool {
    total >= count as f32 * AREA_MIN + gap * count.saturating_sub(1) as f32
}

/// The widths of the side areas among `open` as they are laid out in `total`: a share of it, or
/// what an equal part of the rest is; each area keeps [`AREA_MIN`].
fn side_widths(total: f32, gap: f32, open: &[TabArea], widths: AreaWidths) -> (f32, f32) {
    let sides = [
        (open.contains(&TabArea::Left), widths.left),
        (open.contains(&TabArea::Right), widths.right),
    ];
    let taken = |(open, share): (bool, Option<f32>)| match (open, share) {
        (true, Some(share)) => (share * total).max(AREA_MIN),
        _ => 0.,
    };
    let equal = 1 + sides
        .iter()
        .filter(|(open, share)| *open && share.is_none())
        .count();
    let gaps = gap * open.len().saturating_sub(1) as f32;
    let rest = total - gaps - sides.into_iter().map(taken).sum::<f32>();
    let part = (rest / equal as f32).max(AREA_MIN);
    let width = |side: (bool, Option<f32>)| match side {
        (false, _) => 0.,
        (true, None) => part,
        side => taken(side),
    };
    (width(sides[0]), width(sides[1]))
}

/// The shares after the border of the side area `edge` was dragged to `x` (from the left of the
/// areas): the other side area stays as wide as it is, and the center keeps its least width.
pub(in crate::workspace::areas) fn dragged(
    total: f32,
    gap: f32,
    open: &[TabArea],
    widths: AreaWidths,
    edge: TabArea,
    x: f32,
) -> AreaWidths {
    let (left, right) = side_widths(total, gap, open, widths);
    let gaps = gap * open.len().saturating_sub(1) as f32;
    let most = |other: f32| (total - gaps - other - AREA_MIN).max(AREA_MIN);
    let (left, right) = match edge {
        // The middle of the gap follows the pointer.
        TabArea::Left => ((x - gap / 2.).clamp(AREA_MIN, most(right)), right),
        TabArea::Right => (left, (total - x - gap / 2.).clamp(AREA_MIN, most(left))),
        TabArea::Center => return widths,
    };
    let share = |area: TabArea, width: f32, before: Option<f32>| match open.contains(&area) {
        true => Some(width / total),
        false => before,
    };
    AreaWidths {
        left: share(TabArea::Left, left, widths.left),
        right: share(TabArea::Right, right, widths.right),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [TabArea; 3] = [TabArea::Left, TabArea::Center, TabArea::Right];

    #[test]
    fn areas_fit_while_each_has_its_least_width() {
        assert!(fits(260., 8., 1));
        assert!(fits(528., 8., 2));
        assert!(!fits(527., 8., 2));
        assert!(fits(796., 8., 3));
        assert!(!fits(795., 8., 3));
    }

    #[test]
    fn new_areas_are_equal() {
        let widths = AreaWidths::default();
        assert_eq!(side_widths(1216., 8., &ALL, widths), (400., 400.));
        assert_eq!(side_widths(1008., 8., &ALL[1..], widths), (0., 500.));
        // One with a share of its own; the other takes a half of the rest.
        let widths = AreaWidths {
            left: Some(0.5),
            right: None,
        };
        assert_eq!(side_widths(1216., 8., &ALL, widths), (608., 296.));
    }

    #[test]
    fn a_dragged_border_moves_one_area_and_leaves_the_other() {
        let widths = dragged(1216., 8., &ALL, AreaWidths::default(), TabArea::Left, 304.);
        assert_eq!(widths.left, Some(300. / 1216.));
        assert_eq!(widths.right, Some(400. / 1216.));
        // Not past the least width of the center, nor of its own.
        let far = dragged(1216., 8., &ALL, widths, TabArea::Left, 1200.);
        assert_eq!(far.left, Some(540. / 1216.));
        let near = dragged(1216., 8., &ALL, widths, TabArea::Right, 1210.);
        assert_eq!(near.right, Some(AREA_MIN / 1216.));
        assert_eq!(near.left, widths.left);
    }

    #[test]
    fn a_closed_area_keeps_its_share() {
        let widths = AreaWidths {
            left: Some(0.3),
            right: Some(0.4),
        };
        let dragged = dragged(1000., 0., &ALL[..2], widths, TabArea::Left, 500.);
        assert_eq!(dragged.left, Some(0.5));
        assert_eq!(dragged.right, Some(0.4));
    }
}
