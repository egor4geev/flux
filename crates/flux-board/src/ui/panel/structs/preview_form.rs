use flux_base::input::TextInput;
use gpui::Entity;

/// Owned by one board view. Dropping this form invalidates any in-flight load.
pub(in crate::ui::panel) struct PreviewForm {
    pub(in crate::ui::panel) input: Entity<TextInput>,
    pub(in crate::ui::panel) loading: bool,
    pub(in crate::ui::panel) error: Option<&'static str>,
}
