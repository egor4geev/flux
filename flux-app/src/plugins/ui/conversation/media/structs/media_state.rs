use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use futures::channel::mpsc;
use gpui::{AnyWindowHandle, Bounds, Pixels, SharedString, Task};

use crate::plugins::model::conversation::media::{Playing, Sightings, Video, Voice};
use crate::plugins::ui::conversation::media::WaitingViewer;

/// The players of one conversation's media.
pub(in crate::plugins::ui::conversation) struct Media {
    pub(in crate::plugins::ui::conversation::media) plugin: SharedString,
    pub(in crate::plugins::ui::conversation::media) sightings: Rc<Sightings>,
    /// The conversation was in sight in the active window in the last frame (out of it — the
    /// frames' timer may find it so between frames): the animations play only then.
    pub(in crate::plugins::ui::conversation::media) in_sight: bool,
    /// The window it was drawn in: the frames' timer checks it is still the active one.
    pub(in crate::plugins::ui::conversation::media) window: Option<AnyWindowHandle>,
    pub(in crate::plugins::ui::conversation::media) voice: Option<Voice>,
    /// ▶ pressed on a part not downloaded yet (a voice, a round message): it plays when its
    /// message is put again with the file.
    pub(in crate::plugins::ui::conversation::media) wanted: Option<(String, usize)>,
    /// Parts that can't be played: their ▶ says so (until the message is put again).
    pub(in crate::plugins::ui::conversation::media) failed: HashMap<(String, usize), SharedString>,
    /// Keys whose player failed to open: not tried again each frame.
    pub(in crate::plugins::ui::conversation::media) broken: HashSet<String>,
    /// Parts played since they were put: `media-played` went out.
    pub(in crate::plugins::ui::conversation::media) played: HashSet<(String, usize)>,
    /// The voice part whose waveform is being dragged.
    pub(in crate::plugins::ui::conversation::media) seeking: Option<(String, usize)>,
    /// The round message playing with sound; paused by a click (not by another sound).
    pub(in crate::plugins::ui::conversation::media) loud: Option<(String, usize)>,
    pub(in crate::plugins::ui::conversation::media) loud_paused: bool,
    /// GIFs without `autoplay` pressed to play.
    pub(in crate::plugins::ui::conversation::media) started: HashSet<String>,
    pub(in crate::plugins::ui::conversation::media) videos: HashMap<String, Video>,
    pub(in crate::plugins::ui::conversation::media) animations: HashMap<String, Playing>,
    /// The players of messages removed from the feed, with the frame they left in: a frame later
    /// a message put in the place with the same file takes its player (a sent message's temporary
    /// id becoming the server's: the animation goes on, not from its start), else they go.
    pub(in crate::plugins::ui::conversation::media) orphans: Vec<(u64, Playing)>,
    pub(in crate::plugins::ui::conversation::media) viewer: Option<WaitingViewer>,
    /// The players tell of changes on their threads: the conversation hears them through this.
    pub(in crate::plugins::ui::conversation::media) changes: Option<mpsc::UnboundedSender<()>>,
    pub(in crate::plugins::ui::conversation::media) _listen: Option<Task<()>>,
    /// The frames' timer and its step.
    pub(in crate::plugins::ui::conversation::media) ticker: Option<(Duration, Task<()>)>,
    /// The voice message's second shown last (the status bar's line).
    pub(in crate::plugins::ui::conversation::media) second: Option<u64>,
    /// The volume's slider is open under its icon in the bar; the icon's and the slider's bounds
    /// (the slider follows a drag).
    pub(in crate::plugins::ui::conversation::media) volume_open: bool,
    pub(in crate::plugins::ui::conversation::media) volume_anchor: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(in crate::plugins::ui::conversation::media) volume_track: Rc<Cell<Option<Bounds<Pixels>>>>,
}
