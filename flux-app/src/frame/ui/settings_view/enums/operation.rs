#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::frame::ui::settings_view) enum Operation {
    Install,
    Update,
    Delete,
}
