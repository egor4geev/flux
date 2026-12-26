#[derive(Default)]
pub(in crate::model::markdown) enum Open<'a> {
    #[default]
    None,
    Paragraph(Vec<&'a str>),
    Item {
        depth: usize,
        marker: String,
        checked: Option<bool>,
        lines: Vec<&'a str>,
    },
    Quote(Vec<&'a str>),
}
