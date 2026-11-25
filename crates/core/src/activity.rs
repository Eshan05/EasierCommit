//! Your commits per repository, by day, with whether each one is pushed and whether GitHub will count it once pushed.
//!
//! Each repo's index is cached. Its key is a fingerprint of every branch and remote-tracking tip plus your emails, which
//! `git for-each-ref` produces in milliseconds. While nothing moves, the cache is used as is; when anything moves, that
//! repo alone is re-read. Days whose pushed commits changed are reported so GitHub's cached days can be dropped.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::{cache_key, write_atomic};
use crate::error::AppError;
use crate::git::repo::default_branch;
use crate::git::run::run_git;

const CACHE_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalCommit {
    pub sha: String,
    /// Author date, ISO 8601 with the commit's own offset. Its first 10 characters are the commit's day.
    pub date: String,
    pub subject: String,
    /// Reachable from a remote-tracking branch.
    pub pushed: bool,
    /// Unpushed, on the default branch of a repo with a remote: it should appear on GitHub after a push.
    pub counts_after_push: bool,
}

impl LocalCommit {
    pub fn day(&self) -> &str {
        self.date.get(..10).unwrap_or(&self.date)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct RepoCache {
    version: u32,
    fingerprint: String,
    commits: Vec<LocalCommit>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoActivity {
    pub repo: String,
    pub name: String,
    pub commits: Vec<LocalCommit>,
    /// True when nothing moved since the last scan and the cached index was used.
    pub from_cache: bool,
    #[serde(skip)]
    pub missing_author: bool,
    /// Days whose pushed commits changed since the last scan, so GitHub's cached counts for them are stale.
    #[serde(skip)]
    pub changed_days: Vec<String>,
    /// The repository's shared git folder. Linked worktrees of one repository have the same one.
    #[serde(skip)]
    pub common_dir: String,
    /// The branch GitHub counts commits on, when known.
    #[serde(skip)]
    pub default_branch: Option<String>,
    /// Where a push of the default branch goes; `None` without a remote.
    #[serde(skip)]
    pub push_url: Option<String>,
    /// Why no unpushed commit here will count after a push, when that holds for the whole repository: no remote,
    /// another host, or a fork.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_counted: Option<String>,
}

/// The emails that count as you in this repo: the configured ones plus the repo's own `user.email`, lowercased.
fn authors_of(top: &Path, emails: &[String]) -> BTreeSet<String> {
    let mut authors: BTreeSet<String> = emails.iter().map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty()).collect();
    if let Ok(own) = run_git(top, &["config", "user.email"]) {
        if !own.trim().is_empty() {
            authors.insert(own.trim().to_lowercase());
        }
    }
    authors
}

/// `git log` arguments matching commits by `authors` on any local or remote-tracking branch.
fn author_log_args(authors: &[String]) -> Vec<String> {
    let mut args: Vec<String> = vec!["log".into(), "--branches".into(), "--remotes".into(), "--fixed-strings".into(), "--regexp-ignore-case".into()];
    // `--author` matches "Name <email>"; the brackets make each pattern match the whole email only.
    args.extend(authors.iter().map(|email| format!("--author=<{email}>")));
    args
}

/// Whether the repo has at least one commit by you on any branch. Stops at the first match.
pub fn has_own_commits(root: &str, emails: &[String]) -> bool {
    let top = PathBuf::from(root);
    let authors: Vec<String> = authors_of(&top, emails).into_iter().collect();
    if authors.is_empty() {
        return false;
    }
    let mut args = author_log_args(&authors);
    args.extend(["-1".into(), "--format=%H".into()]);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_git(&top, &refs).is_ok_and(|out| !out.trim().is_empty())
}

/// Commits authored by `emails` (plus the repo's own `user.email`) on any local or remote-tracking branch.
pub fn repo_activity(root: &str, emails: &[String], cache_dir: &Path) -> Result<RepoActivity, AppError> {
    let top = PathBuf::from(root);
    let name = top.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| root.to_string());
    let authors = authors_of(&top, emails);

    let refs = run_git(&top, &["for-each-ref", "--format=%(objectname) %(refname)", "refs/heads", "refs/remotes"])
        .map_err(|_| AppError::NotARepo(root.to_string()))?;
    let common_dir = run_git(&top, &["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .map(|d| d.trim().replace('\\', "/"))
        .unwrap_or_else(|_| root.to_string());
    let authors: Vec<String> = authors.into_iter().collect();
    // Whether a commit counts after a push also depends on the remotes and the default branch, which can change
    // without any ref moving (e.g. `git remote add` before the first fetch).
    let remotes = run_git(&top, &["remote"]).unwrap_or_default();
    let default = default_branch(&top).unwrap_or_default();
    let push_url = push_url(&top, &default, &remotes);
    let fingerprint =
        cache_key(&format!("{CACHE_VERSION}\n{refs}\n{}\n{remotes}\n{default}", authors.join(",")));
    let file = cache_dir.join("repos").join(format!("{}.json", cache_key(root)));
    let previous: Option<RepoCache> = fs::read(&file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .filter(|c: &RepoCache| c.version == CACHE_VERSION);

    if let Some(cache) = &previous {
        if cache.fingerprint == fingerprint {
            return Ok(RepoActivity {
                repo: root.to_string(),
                name,
                commits: cache.commits.clone(),
                from_cache: true,
                missing_author: !refs.trim().is_empty() && authors.is_empty(),
                changed_days: Vec::new(),
                common_dir,
                default_branch: (!default.is_empty()).then_some(default),
                push_url,
                not_counted: None,
            });
        }
    }

    let commits = if refs.trim().is_empty() || authors.is_empty() { Vec::new() } else { scan(&top, &authors)? };
    let changed_days = previous.map(|old| pushed_changes(&old.commits, &commits)).unwrap_or_default();

    let cache = RepoCache { version: CACHE_VERSION, fingerprint, commits };
    let bytes = serde_json::to_vec(&cache).map_err(|e| AppError::Io(e.to_string()))?;
    // A cache that cannot be written only costs a re-scan next time.
    let _ = write_atomic(&file, &bytes);
    Ok(RepoActivity {
        repo: root.to_string(),
        name,
        commits: cache.commits,
        from_cache: false,
        missing_author: !refs.trim().is_empty() && authors.is_empty(),
        changed_days,
        common_dir,
        default_branch: (!default.is_empty()).then_some(default),
        push_url,
        not_counted: None,
    })
}

/// The URL a push of `branch` goes to, the way `git push` picks it: the branch's `pushRemote`, then
/// `remote.pushDefault`, then the branch's own remote, then `origin`, then the only remote. One git call.
fn push_url(top: &Path, branch: &str, remotes: &str) -> Option<String> {
    let names: Vec<&str> = remotes.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if names.is_empty() {
        return None;
    }
    // `--get-regexp` prints `key value`, with section and variable names lowercased.
    let settings = run_git(top, &["config", "--get-regexp", r"^(branch|remote)\."]).unwrap_or_default();
    let get = |key: &str| {
        settings.lines().find_map(|line| {
            let (k, v) = line.split_once(' ')?;
            (k == key).then(|| v.trim().to_string()).filter(|v| !v.is_empty())
        })
    };
    let remote = get(&format!("branch.{branch}.pushremote"))
        .or_else(|| get("remote.pushdefault"))
        .or_else(|| get(&format!("branch.{branch}.remote")))
        .filter(|r| names.contains(&r.as_str()))
        .or_else(|| names.contains(&"origin").then(|| "origin".to_string()))
        .or_else(|| (names.len() == 1).then(|| names[0].to_string()))?;
    get(&format!("remote.{remote}.pushurl")).or_else(|| get(&format!("remote.{remote}.url")))
}

/// Days of commits that became pushed or stopped being pushed: a push, a force-push of rewritten history, or a
/// commit that was made and pushed between two scans. GitHub's count for those days may have changed.
fn pushed_changes(old: &[LocalCommit], new: &[LocalCommit]) -> Vec<String> {
    let pushed = |commits: &[LocalCommit]| -> HashSet<(String, String)> {
        commits.iter().filter(|c| c.pushed).map(|c| (c.sha.clone(), c.day().to_string())).collect()
    };
    let (before, after) = (pushed(old), pushed(new));
    let days: BTreeSet<String> = before.symmetric_difference(&after).map(|(_, day)| day.clone()).collect();
    days.into_iter().collect()
}

fn scan(top: &Path, authors: &[String]) -> Result<Vec<LocalCommit>, AppError> {
    let mut args = author_log_args(authors);
    args.push("--format=%H%x1f%aI%x1f%s%x1e".into());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let log = run_git(top, &refs)?;

    let unpushed: HashSet<String> = lines(run_git(top, &["rev-list", "--branches", "--not", "--remotes"])?);
    let has_remote = !run_git(top, &["remote"]).unwrap_or_default().trim().is_empty();
    let counted: HashSet<String> = match default_branch(top) {
        Some(branch) if has_remote => {
            let head = format!("refs/heads/{branch}");
            match run_git(top, &["rev-list", &head, "--not", "--remotes"]) {
                Ok(out) => lines(out),
                Err(_) => HashSet::new(),
            }
        }
        _ => HashSet::new(),
    };

    Ok(log
        .split('\x1e')
        .filter_map(|record| {
            let mut fields = record.trim_start_matches(['\n', '\r']).splitn(3, '\x1f');
            let sha = fields.next()?.trim().to_string();
            let date = fields.next()?.trim().to_string();
            let subject = fields.next().unwrap_or("").trim_end().to_string();
            if sha.is_empty() || date.len() < 10 {
                return None;
            }
            let pushed = !unpushed.contains(&sha);
            let counts_after_push = counted.contains(&sha);
            Some(LocalCommit { sha, date, subject, pushed, counts_after_push })
        })
        .collect())
}

fn lines(text: String) -> HashSet<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(sha: &str, date: &str, pushed: bool) -> LocalCommit {
        LocalCommit { sha: sha.into(), date: date.into(), subject: String::new(), pushed, counts_after_push: false }
    }

    #[test]
    fn a_push_marks_the_day_of_each_newly_pushed_commit() {
        let old = [commit("a", "2026-11-23T10:00:00+05:30", false)];
        let new = [commit("a", "2026-11-23T10:00:00+05:30", true)];
        assert_eq!(pushed_changes(&old, &new), ["2026-11-23"]);
    }

    #[test]
    fn a_rewritten_push_marks_the_old_and_the_new_day() {
        let old = [commit("a", "2026-11-23T10:00:00+05:30", true)];
        let new = [commit("b", "2026-11-24T10:00:00+05:30", true)];
        assert_eq!(pushed_changes(&old, &new), ["2026-11-23", "2026-11-24"]);
    }

    #[test]
    fn a_commit_made_and_pushed_between_scans_marks_its_day() {
        let new = [commit("c", "2026-11-25T10:00:00+05:30", true)];
        assert_eq!(pushed_changes(&[], &new), ["2026-11-25"]);
        assert!(pushed_changes(&new, &new).is_empty());
    }
}
