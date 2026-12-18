/// An emoji of the table.
#[derive(Debug)]
pub struct Emoji {
    /// The emoji itself, fully qualified.
    pub text: &'static str,
    /// CLDR's English and Russian names: "thumbs up", "большой палец вверх".
    pub name: &'static str,
    pub name_ru: &'static str,
    /// The search's words: lowercased, "ё" as "е", the names' first.
    pub(in crate::plugins::model::emoji) words: &'static str,
    /// How many of `words` are the names'.
    pub(in crate::plugins::model::emoji) name_words: u8,
    /// Its five skin tones' variants in [`data::TONES`](crate::plugins::model::emoji::data::TONES); none — it takes none.
    pub(in crate::plugins::model::emoji) tones: Option<u16>,
}

/// A skin tone: none (the yellow of the emoji), then light → dark (Fitzpatrick 1–2 … 6).
pub type Tone = u8;
