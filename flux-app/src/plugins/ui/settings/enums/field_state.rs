use crate::plugins::ui::settings::{Lines, RecordCard, Row, Secret};

pub(in crate::plugins::ui::settings) enum FieldState {
    /// A switch or a choice: drawn from the stored value; a button, a status, a section: no value.
    Plain,
    /// Text or a number: the field keeps what is typed.
    Input(Row),
    /// A list of strings: a field per row.
    List(Vec<Row>),
    /// A secret: a masked field. What is typed is saved once the typing stops; the field stays
    /// empty when a value is there already — it isn't shown.
    Secret(Secret),
    /// Several lines of text.
    Lines(Lines),
    /// A list of records: a card each.
    Records(Vec<RecordCard>),
}
