/// The groups of the "Sessions" popup, by the day of a session's last activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionAge {
    /// Today, or within the last twelve hours.
    Recent,
    Yesterday,
    Week,
    Earlier,
}
