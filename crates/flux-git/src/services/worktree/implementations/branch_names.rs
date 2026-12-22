use crate::branch::check_branch_name;

/// Converts an arbitrary rendered template (e.g. `"fix/PROJ-123: handle spaces"`) into a valid git
/// branch name that passes [`check_branch_name`].
pub fn sanitize_branch_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_sep = false;
    for ch in raw.trim().chars() {
        let valid = ch.is_ascii_alphanumeric() || matches!(ch, '/' | '-' | '_' | '.');
        if valid {
            out.push(ch);
            prev_sep = false;
        } else if !prev_sep && !out.is_empty() {
            out.push('-');
            prev_sep = true;
        }
    }
    // Collapse forbidden sequences (`..`, `//`, leading/trailing `/`, `.`, `-`, `.lock`).
    let mut parts: Vec<String> = out
        .split('/')
        .filter_map(|seg| {
            let mut s = seg.replace("..", "-");
            while s.starts_with('.') || s.starts_with('-') {
                s.remove(0);
            }
            while s.ends_with('.') || s.ends_with('-') {
                s.pop();
            }
            if s.ends_with(".lock") {
                s.truncate(s.len().saturating_sub(5));
                while s.ends_with('.') || s.ends_with('-') {
                    s.pop();
                }
            }
            (!s.is_empty()).then_some(s)
        })
        .collect();
    if parts.is_empty() {
        parts.push("flux-flow".into());
        parts.push("task".into());
    }
    let mut candidate = parts.join("/");
    if candidate.len() > 80 {
        candidate.truncate(80);
        while candidate.ends_with('/') || candidate.ends_with('.') || candidate.ends_with('-') {
            candidate.pop();
        }
    }
    if !candidate.is_empty() && check_branch_name(&candidate).is_ok() {
        candidate
    } else {
        "flux-flow/task".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_branch_name_handles_arbitrary_templates() {
        assert_eq!(sanitize_branch_name("fix/PROJ-42"), "fix/PROJ-42");
        assert_eq!(
            sanitize_branch_name("  --fix//my..weird task.lock  "),
            "fix/my-weird-task"
        );
        assert_eq!(sanitize_branch_name("..."), "flux-flow/task");
        assert!(check_branch_name(&sanitize_branch_name("feat: hello world")).is_ok());
    }
}
