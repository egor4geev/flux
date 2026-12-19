/// The names [`contribution_sections`](crate::plugins::ui::manager::contribution_sections) can't read from the manifest: the themes and icon sets (from
/// their files), and the problems of reading the contributions.
#[derive(Default)]
pub(crate) struct ContributionNames {
    /// (name, "dark" | "light").
    pub themes: Vec<(String, String)>,
    pub icon_themes: Vec<String>,
    pub problems: Vec<String>,
}
