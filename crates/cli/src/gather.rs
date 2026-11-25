//! Collects what the day, heatmap and limit views need: every registered repo (plus the current one), scanned in
//! parallel through the per-repo cache, and GitHub's counts through the per-day cache.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

use chrono::{Local, NaiveDate};
use easiercommit_core::activity::{repo_activity, RepoActivity};
use easiercommit_core::config::{cache_dir, Config};
use easiercommit_core::error::AppError;
use easiercommit_core::git::repo::repo_root;
use easiercommit_core::github::contributions::{day_counts, invalidate_days, DayCounts};
use easiercommit_core::github::repos::{forks, github_slug, remote_host};
use easiercommit_core::heatmap::{self, GithubCounts, Heatmap};

pub struct Gathered {
    pub config: Config,
    pub repos: Vec<RepoActivity>,
    pub github: Option<DayCounts>,
    pub warnings: Vec<String>,
}

impl Gathered {
    /// The warning threshold in effect: off when it is not below the limit.
    pub fn warn_per_day(&self) -> u32 {
        if self.config.warn_active() { self.config.warn_per_day } else { 0 }
    }

    pub fn heatmap(&self, from: NaiveDate, to: NaiveDate) -> Heatmap {
        let github = self.github.as_ref().map(|g| GithubCounts { login: &g.login, days: &g.days });
        heatmap::build(from, to, Local::now().date_naive(), github, &self.repos, self.config.max_per_day, self.warn_per_day())
    }
}

/// What to count: every registered repo plus the current one with GitHub's numbers, or the current repo alone.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Everything,
    /// The current repo's own git history. GitHub has no cheap per-repo daily count, so it is not asked.
    CurrentRepo,
}

pub fn gather(repo_arg: &str, scope: Scope, offline: bool, refresh: bool, from: NaiveDate, to: NaiveDate) -> Result<Gathered, AppError> {
    let Gathered { config, repos, mut warnings, .. } = gather_repos(repo_arg, scope, offline)?;
    let cache = cache_dir()?;
    let github = if offline || scope == Scope::CurrentRepo {
        None
    } else {
        // GitHub has nothing after today, so only ask up to today.
        let today = Local::now().date_naive();
        let result = if from > today {
            Ok(None)
        } else {
            day_counts(from, to.min(today), refresh, &cache).map(Some)
        };
        match result {
            Ok(Some(counts)) => Some(counts),
            Ok(None) => Some(DayCounts { login: String::new(), days: Default::default(), cached_days: 0, fetched_days: 0 }),
            Err(e) => {
                warnings.push(format!("GitHub counts unavailable ({e}); counting your pushed local commits instead"));
                None
            }
        }
    };
    Ok(Gathered { config, repos, github, warnings })
}

/// The repos alone, without GitHub's daily counts: every registered one plus the current one, or the current one.
pub fn gather_repos(repo_arg: &str, scope: Scope, offline: bool) -> Result<Gathered, AppError> {
    let config = Config::load()?;
    let cache = cache_dir()?;
    let mut roots = if scope == Scope::CurrentRepo { vec![repo_root(repo_arg)?] } else { config.repos.clone() };
    // The repo you are standing in always counts, registered or not.
    if let Ok(root) = repo_root(repo_arg) {
        if !roots.iter().any(|r| same_path(r, &root)) {
            roots.push(root);
        }
    }

    let mut warnings = Vec::new();
    let mut repos = Vec::new();
    let mut pushed_days = Vec::new();
    for (root, result) in scan_all(&roots, &config.emails, &cache) {
        match result {
            Ok(mut activity) => {
                pushed_days.append(&mut activity.changed_days);
                // Linked worktrees of one repository share its history; count it once.
                if repos.iter().any(|r: &RepoActivity| r.common_dir == activity.common_dir) {
                    continue;
                }
                repos.push(activity);
            }
            Err(e) => warnings.push(format!("skipped {root}: {e}")),
        }
    }
    invalidate_days(&cache, &pushed_days);
    // The current-repo view never asks GitHub, so it only uses what earlier runs learned.
    apply_push_targets(&mut repos, &cache, !offline && scope == Scope::Everything, &mut warnings);
    Ok(Gathered { config, repos, github: None, warnings })
}

/// Marks repos whose pushes GitHub will not count: no remote, another host, or a fork. Only repos with unpushed
/// commits that would otherwise count are looked up, so most runs ask GitHub nothing.
fn apply_push_targets(repos: &mut [RepoActivity], cache: &std::path::Path, ask: bool, warnings: &mut Vec<String>) {
    let mut lookups: Vec<(usize, String)> = Vec::new();
    for (i, repo) in repos.iter_mut().enumerate() {
        let Some(url) = &repo.push_url else {
            repo.not_counted = Some("no remote, so nothing here reaches GitHub".into());
            continue;
        };
        match (github_slug(url), remote_host(url)) {
            (Some(slug), _) => {
                if repo.commits.iter().any(|c| c.counts_after_push) {
                    lookups.push((i, slug));
                }
            }
            (None, Some(host)) => repo.not_counted = Some(format!("pushes to {host}, not GitHub")),
            // A local path: where it ends up is unknown, so keep counting.
            (None, None) => {}
        }
    }
    if !lookups.is_empty() {
        let slugs: Vec<String> = lookups.iter().map(|(_, s)| s.clone()).collect();
        let result = forks(&slugs, cache, ask);
        if let Some(e) = result.error {
            warnings.push(format!("could not check which repositories are forks ({e}); counting them as if not"));
        }
        for (i, slug) in lookups {
            if let Some(Some(parent)) = result.known.get(&slug) {
                repos[i].not_counted = Some(format!("{slug} is a fork of {parent}; commits count once merged there"));
            }
        }
    }
    for repo in repos.iter_mut().filter(|r| r.not_counted.is_some()) {
        for commit in &mut repo.commits {
            commit.counts_after_push = false;
        }
    }
}

/// Scans repos on a few threads; each runs git, so more threads than cores only adds contention.
fn scan_all(roots: &[String], emails: &[String], cache: &std::path::Path) -> Vec<(String, Result<RepoActivity, AppError>)> {
    let workers = thread::available_parallelism().map_or(4, |n| n.get()).min(8).min(roots.len().max(1));
    let next = AtomicUsize::new(0);
    let results = Mutex::new(Vec::with_capacity(roots.len()));
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(root) = roots.get(i) else { break };
                let result = repo_activity(root, emails, cache);
                results.lock().unwrap().push((i, root.clone(), result));
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|(i, _, _)| *i);
    results.into_iter().map(|(_, root, result)| (root, result)).collect()
}

pub fn same_path(a: &str, b: &str) -> bool {
    let norm = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_string();
    if cfg!(windows) {
        norm(a).eq_ignore_ascii_case(&norm(b))
    } else {
        norm(a) == norm(b)
    }
}
