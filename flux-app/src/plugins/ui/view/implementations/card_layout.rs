/// A card of a tree of cards (a board's column): its height with the gap under it — fixed, so the
/// list stays virtual — and its parts: the label line, two subtitle lines, the detail line.
pub(in crate::plugins::ui::view) const CARD_GAP: f32 = 8.;

pub(in crate::plugins::ui::view) const CARD_PADDING_Y: f32 = 10.;

pub(in crate::plugins::ui::view) const CARD_LINE_HEIGHT: f32 = 20.;

pub(in crate::plugins::ui::view) const CARD_SUBTITLE_LINE: f32 = 18.;

pub(in crate::plugins::ui::view) const CARD_DETAIL_LINE: f32 = 16.;

/// A card's line of tags (`tree-row.tags`) under the subtitle — in a tree that has any.
pub(in crate::plugins::ui::view) const CARD_TAGS_GAP: f32 = 6.;

pub(in crate::plugins::ui::view) const CARD_TAGS_LINE: f32 = 18.;

/// The buttons at a card's foot (`tree-row.actions`) — in a tree that has any — and at a list
/// row's end.
pub(in crate::plugins::ui::view) const ROW_ACTION_HEIGHT: f32 = 24.;

/// A card's height with the gap under it: the padding, the label line, two subtitle lines, the
/// line of tags when the tree has tags, and the foot — the detail, as tall as a button when the
/// tree has buttons. One height per tree, so the list stays virtual.
pub(in crate::plugins::ui::view) const fn card_height(tags: bool, actions: bool) -> f32 {
    let tags = if tags {
        CARD_TAGS_GAP + CARD_TAGS_LINE
    } else {
        0.
    };
    let foot = if actions {
        ROW_ACTION_HEIGHT
    } else {
        CARD_DETAIL_LINE
    };
    CARD_PADDING_Y * 2.
        + CARD_LINE_HEIGHT
        + 4.
        + CARD_SUBTITLE_LINE * 2.
        + tags
        + 6.
        + foot
        + 2.
        + CARD_GAP
}
