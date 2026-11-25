use std::fmt::Write;

use easiercommit_core::error::AppError;
use easiercommit_core::git::repo::{scan_repo, RepoInfo};

use crate::output::Output;
use crate::style::{pad, paint, BAD, BRANCH, BOLD, DIM, GOOD, SHA};

pub fn run(repo: &str, out: &Output) -> Result<(), AppError> {
    let info = scan_repo(repo)?;
    out.emit(&info, || render(&info));
    Ok(())
}

fn render(info: &RepoInfo) -> String {
    let mut text = String::new();
    let branch = info.current_branch.as_deref().unwrap_or("(detached)");
    let head = info.head.as_deref().unwrap_or("no commits");
    let _ = writeln!(text, "{} on {} ({})", paint(BOLD, &info.path), paint(BRANCH, branch), paint(SHA, head));
    if info.changes.is_empty() {
        let _ = writeln!(text, "{}", paint(DIM, "Nothing to commit."));
        return text;
    }
    let width = info.changes.iter().map(|c| c.path.len()).max().unwrap_or(0);
    for change in &info.changes {
        // Staged green, unstaged red, as `git status` colours them.
        let status = format!("{}{}", paint(GOOD, &change.index_status), paint(BAD, &change.worktree_status));
        let path = match &change.orig_path {
            Some(orig) => format!("{orig} -> {}", change.path),
            None => change.path.clone(),
        };
        let _ = writeln!(
            text,
            "  {status} {}  {} {}",
            pad(BOLD, &path, width),
            paint(GOOD, format!("+{}", change.additions)),
            paint(BAD, format!("-{}", change.deletions))
        );
    }
    text
}
