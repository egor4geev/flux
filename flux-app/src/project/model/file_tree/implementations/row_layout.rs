use crate::base::icons::ICON_SIZE;

/// Rows are inset from the island's edges; the highlight is a rounded box inside the row.
pub(in crate::project) const ROW_INSET: f32 = 6.;

/// Left inset of the box, and the indent per nesting level.
pub(in crate::project) const ROW_PADDING: f32 = 6.;

pub(in crate::project) const INDENT: f32 = 14.;

/// Chevron column: it is empty for files, so icons and names line up with those of directories. The
/// indent guide runs through its middle.
pub(in crate::project) const CHEVRON_WIDTH: f32 = 16.;

/// Gaps: chevron to icon, icon to name.
pub(in crate::project) const ICON_GAP: f32 = 2.;

pub(in crate::project) const NAME_GAP: f32 = 6.;

/// Where the name starts in a row at nesting depth `depth`, measured from the left edge of the
/// list: the ⇧F10 menu is placed under the selected row's name.
pub(in crate::project) fn name_offset(depth: usize) -> f32 {
    ROW_INSET
        + ROW_PADDING
        + depth as f32 * INDENT
        + CHEVRON_WIDTH
        + ICON_GAP
        + ICON_SIZE
        + NAME_GAP
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_line_up_with_nesting() {
        assert_eq!(name_offset(1) - name_offset(0), INDENT);
        // The name is to the right of the icon, and the icon is to the right of the chevron column.
        assert!(name_offset(0) > ROW_INSET + ROW_PADDING + CHEVRON_WIDTH + ICON_SIZE);
    }
}
