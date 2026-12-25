//! Localization: the interface speaks English or Russian.
//!
//! Strings stay English in the code; [`tr`] returns their translation for the current
//! language and falls back to English when a translation is missing. The language is chosen
//! at startup ([`init`]): `FLUX_LANG=en|ru` if set, otherwise the first supported language
//! among the system's preferred languages, otherwise English. Since stage 8.3 Settings →
//! Appearance → Language chooses it too ([`apply_choice`]), while Flux runs: what is drawn next
//! speaks the new language.
//!
//! - `tr("Search files")` — a plain string;
//! - `trf("{0} of {1} files", &[&shown, &total])` — a template with numbered arguments;
//! - `trn(count, "{n} result", "{n} results")` — a count with plural forms (Russian has three).
//!
//! Russian translations live in `model/ru/implementations/*.rs`, one table per area of the UI. The strings name
//! macOS's places (the Finder, the Trash); on Windows [`tr`] takes Windows' words first
//! (`WINDOWS_WORDS`) and translates those.

mod enums {
    pub(super) mod lang;
}
mod implementations {
    pub(super) mod calendar;
    pub(super) mod file_size;
    pub(super) mod language;
}
pub use enums::lang::Lang;
pub use implementations::calendar::month_label;
pub use implementations::file_size::file_size;
pub use implementations::language::{
    apply_choice, init, lang, lang_code, lang_name, override_lang, system_lang, system_languages,
    tr, trf, trn,
};
