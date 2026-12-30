//! Names of JavaScript tests that the runner fills in for every case: `adds %i + %i`, `of $name`,
//! `of ${name}`.

/// What stands in the name between the places the runner fills in; a name without them is one part.
pub(crate) fn fixed_parts(name: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut from = 0;
    let mut at = 0;
    while let Some(next) = name[at..].find(['%', '$']) {
        let sign = at + next;
        match place_length(&name[sign..]) {
            Some(length) => {
                parts.push(&name[from..sign]);
                from = sign + length;
                at = from;
            }
            None => at = sign + 1,
        }
    }
    parts.push(&name[from..]);
    parts
}

/// How long the place that begins here is.
fn place_length(text: &str) -> Option<usize> {
    let rest = &text[1..];
    let first = rest.chars().next()?;
    if text.starts_with('%') {
        return "sdifjop#%$".contains(first).then_some(2);
    }
    match first {
        '#' => Some(2),
        '{' => {
            let mut open = 0;
            let end = rest.find(|char| {
                open += i32::from(char == '{') - i32::from(char == '}');
                open == 0
            })?;
            Some(end + 2)
        }
        _ if first.is_alphabetic() || first == '_' => {
            let end = rest
                .find(|char: char| !(char.is_alphanumeric() || matches!(char, '_' | '.')))
                .unwrap_or(rest.len());
            // The period of the sentence isn't a part of the name.
            Some(1 + rest[..end].trim_end_matches('.').len())
        }
        _ => None,
    }
}

/// Whether the runner may have made `name` of `template`: anything stands in the places, an empty
/// value too, the rest is the same.
pub(crate) fn may_be_named(template: &str, name: &str) -> bool {
    if template == name {
        return true;
    }
    if !template.contains(['%', '$']) {
        return false;
    }
    let parts = fixed_parts(template);
    let [first, middle @ .., last] = parts.as_slice() else {
        return false;
    };
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    for part in middle {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_have_the_name_with_its_places_filled() {
        for (template, name) in [
            ("adds %i + %i", "adds 1 + -2"),
            ("%s%s", "ab"),
            ("of $user.name.", "of Ann."),
            ("of $user.name", "of Ann"),
            ("%s", "a + b"),
            ("of %s", "of "),
            ("%s%s", "a"),
            ("100%% of ${a({})} is $#", "100% of x is 3"),
            ("costs $5", "costs $5"),
            ("%d ü %d", "1 ü 2 ü 3"),
        ] {
            assert!(may_be_named(template, name), "{template} / {name}");
        }
        for (template, name) in [
            ("adds %i + %i", "adds 1 +"),
            ("%s a %s a", "1 a"),
            ("costs $5", "costs 5"),
            ("a%", "ab"),
            ("$", "a"),
            ("of ${name", "of x"),
            ("%s!", "ü"),
        ] {
            assert!(!may_be_named(template, name), "{template} / {name}");
        }
        assert_eq!(fixed_parts("a %s b"), ["a ", " b"]);
        assert_eq!(fixed_parts("50 %"), ["50 %"]);
    }
}
