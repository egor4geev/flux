use crate::services::catalog::Category;

impl Category {
    pub const ALL: [Category; 4] = [
        Category::Languages,
        Category::Themes,
        Category::Icons,
        Category::Tools,
    ];
}
