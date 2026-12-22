//! The CLI's output read: the `models` list and the first line of a message.

/// Parses `<modelId>\t<Display Name>` lines printed by `agy models`.
pub fn parse_models_output(output: &str) -> Vec<(String, String)> {
    let mut models = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (id, name) = match line.split_once('\t') {
            Some((id, name)) => (id.trim(), name.trim()),
            None => (line, line),
        };
        if !id.is_empty() && !models.iter().any(|(existing, _)| existing == id) {
            models.push((
                id.to_string(),
                if name.is_empty() {
                    id.to_string()
                } else {
                    name.to_string()
                },
            ));
        }
    }
    models
}

pub(in crate::services::cli) fn first_non_empty_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|line| !line.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_agy_models_output() {
        let raw = "gemini-4-neon-high\tGemini 4 Neon (High)\n\
                   gemini-4-hydrogen-low\tGemini 4 Hydrogen (Low)\n\
                   gemini-4-neon-high\tDuplicate\n";
        let models = parse_models_output(raw);
        assert_eq!(
            models,
            vec![
                ("gemini-4-neon-high".into(), "Gemini 4 Neon (High)".into()),
                (
                    "gemini-4-hydrogen-low".into(),
                    "Gemini 4 Hydrogen (Low)".into()
                ),
            ]
        );
    }
}
