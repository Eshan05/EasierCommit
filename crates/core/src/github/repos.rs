//! Where a push goes, and whether GitHub will count it there.
//!
//! GitHub counts a commit once it is on the default branch of a repository on github.com that is not a fork.
//! Commits pushed to a fork only count once merged upstream, and commits pushed to another host never count.
//! Whether a repository is a fork is cached per `owner/name` for a week, since it practically never changes.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::session;
use crate::config::write_atomic;
use crate::error::AppError;

const CACHE_VERSION: u32 = 1;
const TTL_SECS: u64 = 7 * 24 * 60 * 60;
/// Repositories per GraphQL query; each is one aliased field.
const BATCH: usize = 50;

/// Host and path of a URL-style remote: `scheme://[user@]host[:port]/path` or scp-like `user@host:path`.
/// `None` for local paths, including Windows ones like `C:/x`.
fn split_remote(url: &str) -> Option<(String, &str)> {
    let url = url.trim();
    let (authority, path) = match url.split_once("://") {
        Some(("file", _)) => return None,
        Some((_, rest)) => rest.split_once('/').unwrap_or((rest, "")),
        None => {
            let (left, path) = url.split_once(':')?;
            // scp-like syntax needs `user@`; without it, `C:/x` would read as host `C`.
            if !left.contains('@') || left.contains('/') {
                return None;
            }
            (left, path)
        }
    };
    let host = authority.rsplit('@').next()?.split(':').next()?.to_ascii_lowercase();
    host.contains('.').then_some((host, path))
}

/// The host of a URL-style remote; `None` for local paths.
pub fn remote_host(url: &str) -> Option<String> {
    split_remote(url).map(|(host, _)| host)
}

/// `owner/name` for a github.com remote. Only GitHub's own name characters are accepted, so the result is safe to
/// put in a query.
pub fn github_slug(url: &str) -> Option<String> {
    let (host, path) = split_remote(url)?;
    if host != "github.com" && host != "www.github.com" {
        return None;
    }
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut parts = path.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let valid = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    (parts.next().is_none() && valid(owner) && valid(name)).then(|| format!("{owner}/{name}"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    /// GitHub knew the repository. False for one that is gone or private to another account.
    found: bool,
    /// The parent's `owner/name` when it is a fork.
    fork_of: Option<String>,
    checked: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Cache {
    version: u32,
    repos: BTreeMap<String, Entry>,
}

fn cache_file(cache_dir: &Path) -> PathBuf {
    cache_dir.join("github").join("repos.json")
}

fn load(file: &Path) -> Cache {
    fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Cache>(&bytes).ok())
        .filter(|c| c.version == CACHE_VERSION)
        .unwrap_or_default()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub struct Forks {
    /// For each repository GitHub knows: `Some(parent)` when it is a fork, `None` when it is not. Repositories
    /// missing here are unknown.
    pub known: BTreeMap<String, Option<String>>,
    /// Why some repositories could not be checked, when asking GitHub failed.
    pub error: Option<AppError>,
}

/// Which of `slugs` are forks. With `ask` false, only the cache is read, however old.
pub fn forks(slugs: &[String], cache_dir: &Path, ask: bool) -> Forks {
    let file = cache_file(cache_dir);
    let cache = load(&file);
    let now = now();
    let mut stale: Vec<&String> = Vec::new();
    for slug in slugs {
        let fresh = cache.repos.get(&slug.to_lowercase()).is_some_and(|e| now.saturating_sub(e.checked) < TTL_SECS);
        if !fresh && !stale.contains(&slug) {
            stale.push(slug);
        }
    }

    let mut fetched = BTreeMap::new();
    let mut failure = None;
    if ask && !stale.is_empty() {
        match fetch(&stale, now) {
            Ok(entries) => fetched = entries,
            Err(e) => failure = Some(e),
        }
        if !fetched.is_empty() {
            // Merge onto what is on disk now, so a concurrent run's answers are kept.
            let mut latest = load(&file);
            latest.version = CACHE_VERSION;
            latest.repos.extend(fetched.clone());
            if let Ok(bytes) = serde_json::to_vec(&latest) {
                let _ = write_atomic(&file, &bytes);
            }
        }
    }

    let mut result = BTreeMap::new();
    for slug in slugs {
        let key = slug.to_lowercase();
        if let Some(entry) = fetched.get(&key).or_else(|| cache.repos.get(&key)) {
            if entry.found {
                result.insert(slug.clone(), entry.fork_of.clone());
            }
        }
    }
    Forks { known: result, error: failure }
}

fn fetch(slugs: &[&String], now: u64) -> Result<BTreeMap<String, Entry>, AppError> {
    let session = session()?;
    let mut entries = BTreeMap::new();
    for chunk in slugs.chunks(BATCH) {
        let mut query = String::from("{");
        for (i, slug) in chunk.iter().enumerate() {
            let (owner, name) = slug.split_once('/').unwrap_or((slug, ""));
            // github_slug only lets letters, digits, `-`, `_` and `.` through, so these need no escaping.
            query += &format!(" r{i}: repository(owner: \"{owner}\", name: \"{name}\") {{ isFork parent {{ nameWithOwner }} }}");
        }
        query += " }";
        // A missing repository is an error for its field only; the others still answer.
        let body = session.graphql_partial(&query)?;
        for (i, slug) in chunk.iter().enumerate() {
            let node = &body["data"][format!("r{i}")];
            let entry = if node.is_null() {
                Entry { found: false, fork_of: None, checked: now }
            } else {
                let fork_of = node["isFork"]
                    .as_bool()
                    .unwrap_or(false)
                    .then(|| node["parent"]["nameWithOwner"].as_str().unwrap_or("its parent").to_string());
                Entry { found: true, fork_of, checked: now }
            };
            entries.insert(slug.to_lowercase(), entry);
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_github_remotes_in_every_url_form() {
        for url in [
            "https://github.com/Owner/repo.git",
            "https://github.com/Owner/repo",
            "https://user@github.com/Owner/repo/",
            "git@github.com:Owner/repo.git",
            "ssh://git@github.com/Owner/repo.git",
            "ssh://git@github.com:22/Owner/repo.git",
            "git://github.com/Owner/repo",
            "https://GitHub.com/Owner/repo.git",
        ] {
            assert_eq!(github_slug(url).as_deref(), Some("Owner/repo"), "{url}");
        }
    }

    #[test]
    fn other_hosts_and_local_paths_are_not_github() {
        assert_eq!(github_slug("https://gitlab.com/o/r.git"), None);
        assert_eq!(remote_host("git@gitlab.com:o/r.git").as_deref(), Some("gitlab.com"));
        assert_eq!(remote_host("https://bitbucket.org/o/r").as_deref(), Some("bitbucket.org"));
        for local in ["C:/repos/remote.git", "../remote.git", "/srv/git/r.git", "file:///srv/r.git"] {
            assert_eq!(remote_host(local), None, "{local}");
        }
        assert_eq!(github_slug("https://github.com/o/r/extra"), None);
        assert_eq!(github_slug("https://github.com/o/r\") { x }"), None, "only safe names reach a query");
    }
}
