/// A row of the settings page, by index in the manifest.
#[derive(Debug, PartialEq)]
pub(crate) enum SettingRow {
    Field(usize),
    Buttons(Vec<usize>),
    Status(usize, Vec<usize>),
}
