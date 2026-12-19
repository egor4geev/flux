/// Something read in the background.
pub(in crate::git::ui::compare) enum Loading<T> {
    Reading,
    Ready(T),
    Failed(String),
}
