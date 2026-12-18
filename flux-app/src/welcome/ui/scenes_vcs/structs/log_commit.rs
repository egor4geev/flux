use crate::welcome::ui::scenes_vcs::LogMessage;

/// A commit of the log: its lane, the lanes passing by, its labels, message and time.
pub(in crate::welcome::ui::scenes_vcs) struct LogCommit {
    pub(in crate::welcome::ui::scenes_vcs) lane: usize,
    pub(in crate::welcome::ui::scenes_vcs) rails: &'static [usize],
    pub(in crate::welcome::ui::scenes_vcs) labels: &'static [(&'static str, bool)],
    pub(in crate::welcome::ui::scenes_vcs) message: LogMessage,
    pub(in crate::welcome::ui::scenes_vcs) time: (bool, &'static str),
}
