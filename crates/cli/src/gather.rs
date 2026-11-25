//! Collects what the day, heatmap and limit views need: every registered repo (plus the current one), scanned in
//! parallel through the per-repo cache, and GitHub's counts through the per-day cache.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

use chrono::{Local, NaiveDate};
use easiercommit_core::activity::{repo_activity, RepoActivity};
use easiercommit_core::config::{cache_dir, Config};
use easiercommit_core::error::AppError;
use easiercommit_core::git::repo::repo_root;
use easiercommit_core::github::contributions::{day_counts, invalidate_days, DayCounts};
use easiercommit_core::github::repos::{
    default_branch_reachability, forks, github_slug, remote_host, Reachability, ReachabilityQuery,
};
use easiercommit_core::heatmap::{self, CachedCommit, CachedCommits, GithubCounts, Heatmap};

use crate::peers::{self, Mode, Placements, Status};

pub struct Gathered {
    pub config: Config,
    pub repos: Vec<RepoActivity>,
    pub github: Option<DayCounts>,
    pub warnings: Vec<String>,
    pub peers: Vec<Status>,
    pub placements: Placements,
    pub cached_commits: CachedCommits,
}

impl Gathered {
    /// The warning threshold in effect: off when it is not below the limit.
    pub fn warn_per_day(&self) -> u32 {
        if self.config.warn_active() { self.config.warn_per_day } else { 0 }
    }

    pub fn heatmap(&self, from: NaiveDate, to: NaiveDate) -> Heatmap {
        let github = self.github.as_ref().map(|g| GithubCounts { login: &g.login, days: &g.days });
        heatmap::build(from, to, Local::now().date_naive(), github, &self.repos, &self.cached_commits, self.config.max_per_day, self.warn_per_day())
    }
}

/// What to count: every registered repo plus the current one with GitHub's numbers, or the current repo alone.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Everything,
    /// The current repo's own git history. GitHub has no cheap per-repo daily count, so it is not asked.
    CurrentRepo,
    Registered,
}

pub fn gather(repo_arg: &str, scope: Scope, offline: bool, refresh: bool, from: NaiveDate, to: NaiveDate, mode: Mode) -> Result<Gathered, AppError> {
    let mut gathered = gather_repos(repo_arg, scope, offline, mode)?;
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
                gathered.warnings.push(format!("GitHub counts unavailable ({e}); counting known pushed commits instead"));
                None
            }
        }
    };
    gathered.github = github;
    // Read the GitHub total before checking reachability. A push between those requests can make the
    // total lag, but cannot make an earlier "absent" result get added to a newer total.
    gathered.cached_commits = reconcile_cached(&gathered, from, to, !offline);
    Ok(gathered)
}

fn reconcile_cached(gathered: &Gathered, from: NaiveDate, to: NaiveDate, online: bool) -> CachedCommits {
    let cached_peers: BTreeSet<_> = gathered.peers.iter().filter_map(Status::cached_name).collect();
    if cached_peers.is_empty() {
        return CachedCommits::new();
    }
    let from = from.to_string();
    let to = to.to_string();
    let mut states = CachedCommits::new();
    let mut queries = Vec::new();
    let mut checked = Vec::new();
    for repo in &gathered.repos {
        let github = repo.push_url.as_deref().and_then(github_slug);
        for commit in &repo.commits {
            if commit.pushed || !commit.counts_after_push || !(from.as_str()..=to.as_str()).contains(&commit.day()) {
                continue;
            }
            let locations = peers::locations(&gathered.placements, &repo.repo, &commit.sha);
            if !locations.iter().any(|location| cached_peers.contains(location.machine.as_str())) {
                continue;
            }
            states.entry(repo.repo.clone()).or_default().insert(commit.sha.clone(), CachedCommit::Unverified);
            if online {
                if let (Some(slug), Some(branch)) = (&github, &repo.default_branch) {
                    queries.push((slug.clone(), branch.as_str(), commit.sha.as_str()));
                    checked.push((&repo.repo, &commit.sha));
                }
            }
        }
    }
    let queries: Vec<_> = queries.iter().map(|(slug, branch, sha)| ReachabilityQuery { slug, branch, sha }).collect();
    for ((repo, sha), result) in checked.into_iter().zip(default_branch_reachability(&queries)) {
        let commits = states.get_mut(repo).expect("query is for a cached commit");
        match result {
            Reachability::OnDefaultBranch => { commits.insert(sha.clone(), CachedCommit::Pushed); }
            Reachability::Absent => { commits.remove(sha); }
            Reachability::Unknown => {}
        }
    }
    states
}

/// The repos alone, without GitHub's daily counts: every registered one plus the current one, or the current one.
pub fn gather_repos(repo_arg: &str, scope: Scope, offline: bool, mode: Mode) -> Result<Gathered, AppError> {
    let mut gathered = gather_local(repo_arg, scope)?;
    let cache = cache_dir()?;
    if scope == Scope::Everything {
        if offline && mode == Mode::RequireLive {
            return Err(AppError::Invalid("--require-live cannot be used offline".into()));
        }
        peers::include(&mut gathered, &cache, mode)?;
    } else if mode == Mode::RequireLive {
        return Err(AppError::Invalid("--require-live requires an account-wide report".into()));
    }
    apply_push_targets(&mut gathered.repos, &cache, !offline && scope == Scope::Everything, &mut gathered.warnings);
    Ok(gathered)
}

pub fn gather_local(repo_arg: &str, scope: Scope) -> Result<Gathered, AppError> {
    let config = Config::load()?;
    let cache = cache_dir()?;
    let mut roots = if scope == Scope::CurrentRepo { vec![repo_root(repo_arg)?] } else { config.repos.clone() };
    // The repo you are standing in always counts, registered or not.
    if scope == Scope::Everything {
        if let Ok(root) = repo_root(repo_arg) {
            if !roots.iter().any(|r| same_path(r, &root)) {
                roots.push(root);
            }
        }
    }

    let mut warnings = Vec::new();
    let mut repos = Vec::new();
    let mut pushed_days = Vec::new();
    for (root, result) in scan_all(&roots, &config.emails, &cache) {
        match result {
            Ok(mut activity) => {
                pushed_days.append(&mut activity.changed_days);
                if activity.missing_author {
                    warnings.push(format!("no author email configured for {root}; its commits are missing"));
                }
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
    Ok(Gathered { config, repos, github: None, warnings, peers: Vec::new(), placements: Placements::new(), cached_commits: CachedCommits::new() })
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
