use flux_search::SearchQuery;

/// Combines the field text and toggles on the UI thread before scheduling a search.
pub(in crate::search) fn search_query(
    text: String,
    case_sensitive: bool,
    whole_word: bool,
    regex: bool,
) -> SearchQuery {
    SearchQuery {
        text,
        case_sensitive,
        whole_word,
        regex,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_keeps_the_text_and_independent_toggles() {
        for (case_sensitive, whole_word, regex) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let query = search_query(" x ".into(), case_sensitive, whole_word, regex);
            assert_eq!(query.text, " x ");
            assert_eq!(
                (query.case_sensitive, query.whole_word, query.regex),
                (case_sensitive, whole_word, regex)
            );
        }
    }
}
