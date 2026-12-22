use std::fs;
use std::path::{Path, PathBuf};

use gpui::prelude::*;
use gpui::{Div, div, px};

use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;

/// The branch a project's repository is on, from its `.git/HEAD` (a worktree's `.git` file points
/// to its git directory); a detached HEAD gives the short commit. Only a repository at the project's
/// root counts: reading it is cheap enough to do as the popup opens.
pub(crate) fn head_branch(root: &Path) -> Option<String> {
    let dot_git = root.join(".git");
    let git_dir = if dot_git.is_file() {
        let text = fs::read_to_string(&dot_git).ok()?;
        let dir = PathBuf::from(text.trim().strip_prefix("gitdir:")?.trim());
        if dir.is_absolute() {
            dir
        } else {
            root.join(dir)
        }
    } else {
        dot_git
    };
    parse_head(&fs::read_to_string(git_dir.join("HEAD")).ok()?)
}

/// `ref: refs/heads/main` → "main"; a commit → its first 7 characters.
fn parse_head(text: &str) -> Option<String> {
    let head = text.trim();
    if let Some(reference) = head.strip_prefix("ref:") {
        let reference = reference.trim();
        let branch = reference.strip_prefix("refs/heads/").unwrap_or(reference);
        return (!branch.is_empty()).then(|| branch.to_string());
    }
    (head.len() >= 7 && head.chars().all(|c| c.is_ascii_hexdigit())).then(|| head[..7].to_string())
}

/// The branch after the path: the branch glyph and its name, in the branches' violet.
pub(crate) fn branch_label(branch: &str, ui: UiColors) -> Div {
    div()
        .flex_none()
        .max_w(px(140.))
        .flex()
        .items_center()
        .gap_1()
        .text_color(ui.violet)
        .child(icon(IconName::Branch, ui.violet).size(px(11.)).flex_none())
        .child(div().min_w_0().truncate().child(branch.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_names_the_branch_or_the_commit() {
        assert_eq!(
            parse_head("ref: refs/heads/main\n").as_deref(),
            Some("main")
        );
        assert_eq!(
            parse_head("ref: refs/heads/feature/login").as_deref(),
            Some("feature/login")
        );
        assert_eq!(
            parse_head("3b15ed6c0f7603e4008e5aa1\n").as_deref(),
            Some("3b15ed6")
        );
        assert_eq!(parse_head("garbage"), None);
        assert_eq!(parse_head("ref: "), None);
    }

    #[test]
    fn the_branch_comes_from_the_repository_and_a_worktree_file() {
        let dir = std::env::temp_dir().join(format!("flux-project-popup-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        let repo = dir.join("repo");
        fs::create_dir_all(repo.join(".git")).unwrap();
        fs::write(repo.join(".git/HEAD"), "ref: refs/heads/develop\n").unwrap();
        assert_eq!(head_branch(&repo).as_deref(), Some("develop"));
        // A worktree: `.git` is a file pointing to the worktree's git directory.
        let worktree = dir.join("worktree");
        let git_dir = dir.join("repo/.git/worktrees/wt");
        fs::create_dir_all(&git_dir).unwrap();
        fs::create_dir_all(&worktree).unwrap();
        fs::write(git_dir.join("HEAD"), "ref: refs/heads/hotfix\n").unwrap();
        fs::write(
            worktree.join(".git"),
            format!("gitdir: {}\n", git_dir.display()),
        )
        .unwrap();
        assert_eq!(head_branch(&worktree).as_deref(), Some("hotfix"));
        assert_eq!(head_branch(&dir), None);
        fs::remove_dir_all(&dir).ok();
    }
}
