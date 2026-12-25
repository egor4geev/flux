use std::path::PathBuf;

use crate::search::model::file_finder::FileQuery;
use crate::workspace::Location;

impl FileQuery {
    /// `name`, `name:line` and `name:line:column`; a colon with nothing after it yet is on the way to
    /// a line. Anything else after a colon belongs to the name.
    pub(in crate::search) fn parse(query: &str) -> Self {
        let query = query.trim();
        let mut parts = query.splitn(3, ':');
        let path = parts.next().unwrap_or_default();
        let numbers: Vec<&str> = parts.collect();
        let is_number =
            |part: &&str| part.is_empty() || part.parse::<usize>().is_ok_and(|number| number > 0);
        if !numbers.iter().all(is_number) {
            return Self {
                path: query.to_string(),
                line: None,
                column: None,
            };
        }
        let number = |index: usize| numbers.get(index).and_then(|part| part.parse().ok());
        let line = number(0);
        Self {
            path: path.trim_end().to_string(),
            line,
            column: line.and(number(1)),
        }
    }

    /// The place in the file the query names, if it does.
    pub(in crate::search) fn location(&self, path: PathBuf) -> Option<Location> {
        let column = self.column.map_or(0, |column| column - 1);
        self.line.map(|line| Location {
            path,
            line: line - 1,
            start: column,
            end: column,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_after_the_name_is_not_matched() {
        let parsed = |query: &str| {
            let query = FileQuery::parse(query);
            (query.path, query.line, query.column)
        };
        assert_eq!(parsed(" main "), ("main".into(), None, None));
        assert_eq!(parsed("main.rs:12"), ("main.rs".into(), Some(12), None));
        assert_eq!(
            parsed("src/main.rs:12:5"),
            ("src/main.rs".into(), Some(12), Some(5))
        );
        // On the way to a number, and after one.
        assert_eq!(parsed("main.rs:"), ("main.rs".into(), None, None));
        assert_eq!(parsed("main.rs:12:"), ("main.rs".into(), Some(12), None));
        // Not places.
        assert_eq!(parsed("a:b"), ("a:b".into(), None, None));
        assert_eq!(parsed("main.rs:0"), ("main.rs:0".into(), None, None));
        assert_eq!(parsed(""), (String::new(), None, None));
    }

    #[test]
    fn places_are_counted_from_one() {
        let location = FileQuery::parse("a:3:7").location("/p/a".into()).unwrap();
        assert_eq!((location.line, location.start, location.end), (2, 6, 6));
        let location = FileQuery::parse("a:3").location("/p/a".into()).unwrap();
        assert_eq!((location.line, location.start), (2, 0));
        assert!(FileQuery::parse("a").location("/p/a".into()).is_none());
    }
}
