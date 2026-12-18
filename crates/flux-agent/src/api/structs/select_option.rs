/// One option in a [`SettingKind::Select`] setting.
///
/// [`SettingKind::Select`]: crate::SettingKind::Select
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}
