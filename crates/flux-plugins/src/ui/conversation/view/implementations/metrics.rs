//! The sizes of the feed: one place for the drawing and for the measuring before it.

use std::time::Duration;

/// The feed's column: centered, no wider than this (the agents' chats have the same one).
pub(in crate::ui::conversation) const COLUMN_WIDTH: f32 = 780.;

pub(in crate::ui::conversation) const COLUMN_PADDING: f32 = 14.;

/// A bubble is no wider than this, and than [`BUBBLE_SHARE`] of the column.
pub(in crate::ui::conversation::view) const BUBBLE_WIDTH: f32 = 540.;

pub(in crate::ui::conversation::view) const BUBBLE_SHARE: f32 = 0.76;

/// In a column narrower than this a bubble may take [`NARROW_SHARE`] of it: a wide share of a
/// narrow window leaves the text no room.
pub(in crate::ui::conversation::view) const NARROW_COLUMN: f32 = 460.;

pub(in crate::ui::conversation::view) const NARROW_SHARE: f32 = 0.88;

pub(in crate::ui::conversation::view) const BUBBLE_MIN_WIDTH: f32 = 82.;

pub(in crate::ui::conversation::view) const BUBBLE_RADIUS: f32 = 14.;

/// A bubble's upper corner toward its author's side.
pub(in crate::ui::conversation::view) const TAIL_RADIUS: f32 = 6.;

pub(in crate::ui::conversation::view) const BUBBLE_PADDING_X: f32 = 12.;

pub(in crate::ui::conversation::view) const BUBBLE_PADDING_TOP: f32 = 8.;

pub(in crate::ui::conversation::view) const BUBBLE_PADDING_BOTTOM: f32 = 6.;

pub(in crate::ui::conversation::view) const AVATAR_SIZE: f32 = 28.;

pub(in crate::ui::conversation::view) const AVATAR_GAP: f32 = 8.;

/// Between messages of different authors, and within a run.
pub(in crate::ui::conversation::view) const MESSAGE_GAP: f32 = 11.;

pub(in crate::ui::conversation::view) const RUN_GAP: f32 = 3.;

/// Under the last message of the feed.
pub(in crate::ui::conversation::view) const FEED_END: f32 = 12.;

/// The row under a message's text: its reactions, its time and marks.
pub(in crate::ui::conversation::view) const META_HEIGHT: f32 = 18.;

pub(in crate::ui::conversation) const PHOTO_WIDTH: f32 = 340.;

pub(in crate::ui::conversation) const PHOTO_HEIGHT: f32 = 360.;

pub(in crate::ui::conversation::view) const ALBUM_GAP: f32 = 3.;

pub(in crate::ui::conversation::view) const STICKER_SIZE: f32 = 160.;

pub(in crate::ui::conversation::view) const FILE_ICON: f32 = 36.;

/// The thumbnail of a picture file's chip in the field.
pub(in crate::ui::conversation::view) const CHIP_THUMBNAIL: f32 = 18.;

/// Ask for older / newer history this many items before the edge becomes visible.
pub(in crate::ui::conversation::view) const LOAD_AHEAD: usize = 8;

/// `visible` goes out at most this often while scrolling.
pub(in crate::ui::conversation) const VISIBLE_EVERY: Duration = Duration::from_millis(200);

/// `draft-changed` goes out this long after the typing stops.
pub(in crate::ui::conversation::view) const DRAFT_DELAY: Duration = Duration::from_millis(300);

/// A revealed message stays marked this long.
pub(in crate::ui::conversation::view) const REVEAL_MARK: Duration = Duration::from_millis(1400);

pub(in crate::ui::conversation) const TEXT_SIZE: f32 = 13.5;

pub(in crate::ui::conversation) const LINE_HEIGHT: f32 = 20.;
