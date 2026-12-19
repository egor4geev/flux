use std::collections::HashMap;

use crate::Highlight;

pub(in crate::model::highlight) fn resolve(
    capture: &str,
    scopes: &HashMap<&str, Highlight>,
) -> Option<Highlight> {
    if capture.starts_with('_') {
        return None;
    }
    let mut name = capture;
    loop {
        if let Some(&highlight) = scopes.get(name) {
            return Some(highlight);
        }
        name = name.rsplit_once('.')?.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_by_dots() {
        let scopes = HashMap::from([
            ("function", Highlight(0)),
            ("function.method", Highlight(1)),
        ]);
        assert_eq!(
            resolve("function.method.builtin", &scopes),
            Some(Highlight(1))
        );
        assert_eq!(resolve("function.builtin", &scopes), Some(Highlight(0)));
        assert_eq!(resolve("function", &scopes), Some(Highlight(0)));
        assert_eq!(resolve("keyword", &scopes), None);
        assert_eq!(resolve("_private", &scopes), None);
        assert_eq!(resolve("", &scopes), None);
    }
}
