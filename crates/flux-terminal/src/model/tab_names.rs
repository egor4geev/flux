//! What the tabs are called: a repeated name gets a number.

use gpui::SharedString;

/// The titles as the tabs show them: the second "zsh" is "zsh (2)", the third "zsh (3)".
pub(crate) fn numbered(titles: &[SharedString]) -> Vec<SharedString> {
    titles
        .iter()
        .enumerate()
        .map(|(index, title)| {
            let before = titles[..index].iter().filter(|other| *other == title);
            match before.count() {
                0 => title.clone(),
                count => format!("{title} ({})", count + 1).into(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_names_are_numbered() {
        let names = |titles: &[&str]| {
            let titles: Vec<SharedString> = titles
                .iter()
                .map(|title| title.to_string().into())
                .collect();
            let named = numbered(&titles);
            named
                .iter()
                .map(|name| name.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&["zsh"]), ["zsh"]);
        assert_eq!(
            names(&["zsh", "cargo", "zsh", "zsh", "cargo"]),
            ["zsh", "cargo", "zsh (2)", "zsh (3)", "cargo (2)"]
        );
        // A name of one's own takes part as any other.
        assert_eq!(
            names(&["Сервер", "zsh", "Сервер"]),
            ["Сервер", "zsh", "Сервер (2)"]
        );
        assert!(names(&[]).is_empty());
    }
}
