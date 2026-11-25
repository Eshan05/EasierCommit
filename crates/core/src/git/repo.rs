use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::error::AppError;

use super::log::parse_numstat_z;
use super::run::run_git;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoInfo {
    /// Canonical work-tree root (Resolved via `git rev-parse --show-toplevel`).
    pub path: String,
    pub name: String,
    pub current_branch: Option<String>,
    /// Best-effort default branch. What GitHub counts contributions against.
    pub default_branch: Option<String>,
    /// Short HEAD SHA, if any commits exist.
    pub head: Option<String>,
    /// Number of commits reachable from HEAD. None if no commits.
    pub commit_count: Option<u32>,
    /// Committer time of HEAD, epochms. None if no commits.
    pub last_commit_ms: Option<i64>,
    /// Committer time of the first reachable commit, epoch milliseconds. None if no commits.
    pub first_commit_ms: Option<i64>,
    /// Local `user.email`. Must match a verified GitHub email to count.
    pub user_email: Option<String>,
    pub user_name: Option<String>,
    pub has_remote: bool,
    /// Normalized https web URL of the first remote ("Open on GitHub" links).
    pub remote_url: Option<String>,
    pub changes: Vec<ChangeEntry>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeEntry {
    pub path: String,
    /// Original path for renames/copies.
    pub orig_path: Option<String>,
    /// Porcelain index (Staged) status char, EX: "M", "A", "D", " ".
    pub index_status: String,
    /// Porcelain work-tree (Unstaged) status char.
    pub worktree_status: String,
    pub staged: bool,
    pub untracked: bool,
    /// Lines added vs HEAD (For untracked files, the whole file's line count).
    pub additions: u32,
    /// Lines deleted vs HEAD.
    pub deletions: u32,
    /// Total line count of the current working-tree file. None if the file is deleted, binary, or too large to count.
    pub loc: Option<u32>,
    /// Filesystem last-modified time, epoch milliseconds. None if unavailable.
    pub mtime_ms: Option<i64>,
}

/// Work-tree root for any folder inside a repository. Change and commit paths are relative to it.
pub fn repo_root(path: &str) -> Result<String, AppError> {
    let p = PathBuf::from(path);
    if !p.exists() {
        return Err(AppError::Invalid(format!("path does not exist: {path}")));
    }
    run_git(&p, &["rev-parse", "--show-toplevel"])
        .ok()
        .filter(|root| !root.is_empty())
        .ok_or_else(|| AppError::NotARepo(path.to_string()))
}

pub fn scan_repo(path: &str) -> Result<RepoInfo, AppError> {
    let p = PathBuf::from(path);
    if !p.exists() {
        return Err(AppError::Invalid(format!("path does not exist: {path}")));
    }

    let inside = run_git(&p, &["rev-parse", "--is-inside-work-tree"])
        .map_err(|_| AppError::NotARepo(path.to_string()))?;
    if inside.trim() != "true" {
        return Err(AppError::NotARepo(path.to_string()));
    }

    // Resolve to the work-tree root so a subfolder selection still maps to the repo.
    let toplevel =
        run_git(&p, &["rev-parse", "--show-toplevel"]).unwrap_or_else(|_| path.to_string());
    let top = PathBuf::from(&toplevel);

    let current_branch = run_git(&top, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .filter(|s| s != "HEAD" && !s.is_empty());
    let head = run_git(&top, &["rev-parse", "--short", "HEAD"])
        .ok()
        .filter(|s| !s.is_empty());
    let commit_count = run_git(&top, &["rev-list", "--count", "HEAD"])
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok());
    // Committer time of HEAD, epochms. For "time since last commit".
    let last_commit_ms = run_git(&top, &["log", "-1", "--format=%ct", "HEAD"])
        .ok()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .map(|secs| secs * 1000);
    let first_commit_ms = run_git(&top, &["log", "--reverse", "-1", "--format=%ct", "HEAD"])
        .ok()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .map(|secs| secs * 1000);
    let user_email = run_git(&top, &["config", "user.email"])
        .ok()
        .filter(|s| !s.is_empty());
    let user_name = run_git(&top, &["config", "user.name"])
        .ok()
        .filter(|s| !s.is_empty());
    let remotes = run_git(&top, &["remote"]).unwrap_or_default();
    let has_remote = !remotes.trim().is_empty();
    let remote_url = remotes
        .lines()
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|name| run_git(&top, &["remote", "get-url", name]).ok())
        .and_then(|url| web_url(&url));
    let default_branch = default_branch(&top);

    let raw = run_git(
        &top,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    let mut changes = parse_status(&raw);
    augment_stats(&top, &mut changes);

    let name = top
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| toplevel.clone());

    Ok(RepoInfo {
        path: toplevel,
        name,
        current_branch,
        default_branch,
        head,
        commit_count,
        last_commit_ms,
        first_commit_ms,
        user_email,
        user_name,
        has_remote,
        remote_url,
        changes,
    })
}

pub fn stage_change(repo: &str, path: &str) -> Result<(), AppError> {
    let top = PathBuf::from(repo);
    run_git(&top, &["add", "--", path]).map(|_| ())
}

pub fn unstage_change(repo: &str, path: &str) -> Result<(), AppError> {
    let top = PathBuf::from(repo);
    run_git(&top, &["reset", "--", path]).map(|_| ())
}

/// Normalize a git remote URL (ssh or https) to an https web base URL. `git@github.com:o/r.git` → `https://github.com/o/r`. Returns None for shapes we don't recognize
fn web_url(remote: &str) -> Option<String> {
    let r = remote.trim().trim_end_matches('/').trim_end_matches(".git");
    if r.is_empty() {
        return None;
    }
    if let Some(rest) = r.strip_prefix("git@") {
        // host:owner/repo
        if let Some((host, path)) = rest.split_once(':') {
            return Some(format!("https://{host}/{path}"));
        }
    }
    if let Some(rest) = r.strip_prefix("ssh://") {
        let rest = rest.strip_prefix("git@").unwrap_or(rest);
        return Some(format!("https://{rest}"));
    }
    if r.starts_with("https://") || r.starts_with("http://") {
        return Some(r.to_string());
    }
    None
}

/// Best-effort default branch: prefer `origin/HEAD`, then a local `main`/`master`.
pub fn default_branch(top: &Path) -> Option<String> {
    if let Ok(s) = run_git(
        top,
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
    ) {
        if let Some((_, branch)) = s.split_once('/') {
            return Some(branch.to_string());
        }
    }
    for cand in ["main", "master"] {
        if run_git(
            top,
            &["rev-parse", "--verify", &format!("refs/heads/{cand}")],
        )
        .is_ok()
        {
            return Some(cand.to_string());
        }
    }
    None
}

/// Parse `git status --porcelain=v1 -z` output. With `-z`, records are NUL-separated and paths are unquoted; rename/copy records are followed by an extra NUL-separated original path.
fn parse_status(raw: &str) -> Vec<ChangeEntry> {
    let mut entries = Vec::new();
    let mut tokens = raw.split('\0');

    while let Some(token) = tokens.next() {
        // First two chars are the XY status, third is a space, then the path.
        if token.len() < 4 {
            continue;
        }
        let index_status = token[0..1].to_string();
        let worktree_status = token[1..2].to_string();
        let path = token[3..].to_string();

        let is_rename = index_status == "R"
            || index_status == "C"
            || worktree_status == "R"
            || worktree_status == "C";
        let orig_path = if is_rename {
            tokens.next().map(str::to_string)
        } else {
            None
        };

        let untracked = index_status == "?" && worktree_status == "?";
        let staged = !untracked && index_status != " " && index_status != "?";

        entries.push(ChangeEntry {
            path,
            orig_path,
            index_status,
            worktree_status,
            staged,
            untracked,
            additions: 0,
            deletions: 0,
            loc: None,
            mtime_ms: None,
        });
    }
    entries
}

/// Fill in per-file change size (vs HEAD), total line count, and fs mtime.
/// Best-effort: Anything that fails just leaves the defaults.
fn augment_stats(top: &Path, changes: &mut [ChangeEntry]) {
    // One diff covers staged + unstaged edits to tracked files, keyed by path.
    let numstat = run_git(top, &["diff", "HEAD", "--numstat", "-z"]).unwrap_or_default();
    let diff: HashMap<String, (u32, u32, bool)> = parse_numstat_z(&numstat);

    for ch in changes.iter_mut() {
        let full = top.join(&ch.path);
        if let Ok(md) = std::fs::metadata(&full) {
            ch.mtime_ms = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64);
            ch.loc = count_lines(&full);
        }
        if let Some(&(add, del, _bin)) = diff.get(&ch.path) {
            ch.additions = add;
            ch.deletions = del;
        } else if ch.untracked {
            // Brand-new file: Every line is an addition.
            ch.additions = ch.loc.unwrap_or(0);
        }
    }
}

/// Count newline-delimited lines in a text file. Returns None for binary files (those containing a NUL byte) or files larger than ~8 MB.
fn count_lines(path: &Path) -> Option<u32> {
    let data = std::fs::read(path).ok()?;
    if data.len() > 8_000_000 || data.contains(&0) {
        return None;
    }
    let mut lines = data.iter().filter(|&&b| b == b'\n').count();
    if data.last().is_some_and(|&b| b != b'\n') {
        lines += 1; // A final line without a trailing newline still counts
    }
    Some(lines as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modified_added_untracked() {
        // "<XY> <path>\0" records.
        let raw = "M  src/a.rs\0 M src/b.rs\0?? new.txt\0";
        let got = parse_status(raw);
        assert_eq!(got.len(), 3);

        assert_eq!(got[0].path, "src/a.rs");
        assert_eq!(got[0].index_status, "M");
        assert!(got[0].staged);
        assert!(!got[0].untracked);

        assert_eq!(got[1].path, "src/b.rs");
        assert_eq!(got[1].worktree_status, "M");
        assert!(!got[1].staged);

        assert_eq!(got[2].path, "new.txt");
        assert!(got[2].untracked);
        assert!(!got[2].staged);
    }

    #[test]
    fn parses_rename_with_orig_path() {
        let raw = "R  new_name.rs\0old_name.rs\0M  other.rs\0";
        let got = parse_status(raw);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].path, "new_name.rs");
        assert_eq!(got[0].orig_path.as_deref(), Some("old_name.rs"));
        assert_eq!(got[1].path, "other.rs");
        assert_eq!(got[1].orig_path, None);
    }

    #[test]
    fn ignores_trailing_empty_token() {
        assert!(parse_status("").is_empty());
        assert!(parse_status("\0").is_empty());
    }
}
