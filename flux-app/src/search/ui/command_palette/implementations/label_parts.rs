use crate::search::ui::command_palette::LabelParts;

impl LabelParts {
    /// `label` is "namespace: name"; `namespace_chars` is the namespace length (0 if there is
    /// none); `positions` are the label characters that matched the query.
    pub(in crate::search::ui::command_palette) fn new(
        label: &str,
        namespace_chars: usize,
        positions: &[usize],
    ) -> Self {
        let title_start = if namespace_chars == 0 {
            0
        } else {
            namespace_chars + 2
        };
        let namespace = label.chars().take(namespace_chars).collect();
        let title = label.chars().skip(title_start).collect();
        Self {
            namespace,
            namespace_positions: positions
                .iter()
                .copied()
                .filter(|&p| p < namespace_chars)
                .collect(),
            title,
            title_positions: positions
                .iter()
                .filter_map(|&p| p.checked_sub(title_start))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_positions_split_between_chip_and_title() {
        // "editor: move left": 0–5 is "editor", 6–7 is ": ", from 8 on is "move left".
        let parts = LabelParts::new("editor: move left", 6, &[0, 1, 7, 8, 13]);
        assert_eq!(parts.namespace, "editor");
        assert_eq!(parts.namespace_positions, [0, 1]);
        assert_eq!(parts.title, "move left");
        assert_eq!(parts.title_positions, [0, 5]);
        // Without a namespace, everything is the name.
        let parts = LabelParts::new("quit", 0, &[0, 3]);
        assert_eq!(parts.namespace, "");
        assert_eq!(parts.title, "quit");
        assert_eq!(parts.title_positions, [0, 3]);
    }
}
