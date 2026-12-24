/// What a page's row in the sidebar says beside its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::frame::ui::settings_view) enum Badge {
    /// So many things wait for the user there.
    Count(usize),
    /// Something new is there.
    Call,
}
