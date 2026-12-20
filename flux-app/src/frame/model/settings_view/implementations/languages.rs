/// Formats the language label before a server row is drawn.
pub(in crate::frame) fn languages(
    extensions: &[String],
    file_names: &[String],
    plugin: &str,
) -> String {
    let files = extensions
        .iter()
        .map(|extension| format!(".{extension}"))
        .chain(file_names.iter().cloned())
        .collect::<Vec<_>>()
        .join(" ");
    if files.is_empty() {
        plugin.to_string()
    } else {
        format!("{} · {files}", plugin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_label_lists_extensions_then_exact_names() {
        assert_eq!(languages(&[], &[], "Rust"), "Rust");
        assert_eq!(
            languages(&["rs".into()], &["Cargo.toml".into()], "Rust"),
            "Rust · .rs Cargo.toml"
        );
    }
}
