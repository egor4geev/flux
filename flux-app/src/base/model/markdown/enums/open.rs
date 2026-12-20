#[derive(Default)]
pub(in crate::base::model::markdown) enum Open<'a> {
    #[default]
    None,
    Paragraph(Vec<&'a str>),
    Item {
        depth: usize,
        marker: String,
        lines: Vec<&'a str>,
    },
    Quote(Vec<&'a str>),
}
