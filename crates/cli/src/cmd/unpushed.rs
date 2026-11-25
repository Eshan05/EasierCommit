use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;
use std::path::Path;

use easiercommit_core::activity::RepoActivity;
use easiercommit_core::error::AppError;
use easiercommit_core::git::run::run_git;
use serde::Serialize;

use crate::gather::{gather_repos, Scope};
use crate::output::{warn, Output};
use crate::style::{pad, paint, BOLD, BRANCH, DIM, GOOD, NAME, SHA, WARN, BAD};
use crate::Globals;

#[derive(clap::Args)]
pub struct Args {
    /// Only the repository `-C` names (the current one by default).
    #[arg(long)]
    only_repo: bool,

    #[command(flatten)]
    pub at: crate::RepoArg,

    #[command(flatten)]
    network: crate::Network,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    /// Unpushed commits by you, in every repository.
    total: usize,
    /// The ones GitHub will count once pushed.
    counted: usize,
    repos: Vec<Repo>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    warnings: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Repo {
    repo: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    default_branch: Option<String>,
    /// Why nothing here counts after a push, when that holds for the whole repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    not_counted: Option<String>,
    commits: Vec<Commit>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Commit {
    sha: String,
    date: String,
    subject: String,
    /// Local branches holding the commit.
    branches: Vec<String>,
    /// GitHub will count it once pushed.
    counts: bool,
    /// Why it will not count.
    #[serde(skip_serializing_if = "Option::is_none")]
    why_not: Option<String>,
}

pub fn run(globals: &Globals, args: Args, out: &Output) -> Result<(), AppError> {
    let scope = if args.only_repo { Scope::CurrentRepo } else { Scope::Everything };
    let gathered = gather_repos(&globals.repo, scope, args.network.offline)?;
    warn(&gathered.warnings);

    let mut repos: Vec<Repo> = gathered.repos.iter().filter_map(unpushed).collect();
    repos.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.repo.cmp(&b.repo)));
    let report = Report {
        total: repos.iter().map(|r| r.commits.len()).sum(),
        counted: repos.iter().flat_map(|r| &r.commits).filter(|c| c.counts).count(),
        repos,
        warnings: gathered.warnings,
    };
    out.emit(&report, || render(&report));
    Ok(())
}

fn unpushed(activity: &RepoActivity) -> Option<Repo> {
    let mut commits: Vec<_> = activity.commits.iter().filter(|c| !c.pushed).collect();
    if commits.is_empty() {
        return None;
    }
    commits.sort_by(|a, b| b.date.cmp(&a.date));
    let branches = branches_of(Path::new(&activity.repo));
    let default = activity.default_branch.as_deref();
    let commits = commits
        .into_iter()
        .map(|c| {
            let on: Vec<String> = branches.get(&c.sha).cloned().unwrap_or_default();
            let why_not = (!c.counts_after_push).then(|| {
                if let Some(reason) = &activity.not_counted {
                    reason.clone()
                } else {
                    match default {
                        Some(d) if !on.iter().any(|b| b == d) => format!("not on {d}, the default branch"),
                        Some(_) => "on the default branch, but GitHub would not count it".into(),
                        None => "the default branch is unknown".into(),
                    }
                }
            });
            Commit {
                sha: c.sha.chars().take(7).collect(),
                date: c.date.clone(),
                subject: c.subject.clone(),
                branches: on,
                counts: c.counts_after_push,
                why_not,
            }
        })
        .collect();
    Some(Repo {
        repo: activity.repo.clone(),
        name: activity.name.clone(),
        default_branch: activity.default_branch.clone(),
        not_counted: activity.not_counted.clone(),
        commits,
    })
}

/// Full SHA → local branches whose unpushed part holds it. Two git calls: the unpushed commits with their parents,
/// and the branch tips; each branch is then walked back in memory until it reaches pushed history.
fn branches_of(top: &Path) -> BTreeMap<String, Vec<String>> {
    let graph = run_git(top, &["rev-list", "--branches", "--not", "--remotes", "--parents"]).unwrap_or_default();
    let parents: HashMap<&str, Vec<&str>> = graph
        .lines()
        .filter_map(|line| {
            let mut shas = line.split_whitespace();
            Some((shas.next()?, shas.collect()))
        })
        .collect();
    let tips = run_git(top, &["for-each-ref", "--format=%(objectname) %(refname)", "refs/heads"]).unwrap_or_default();
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (tip, full) in tips.lines().filter_map(|l| l.trim().split_once(' ')) {
        let branch = full.trim_start_matches("refs/heads/").to_string();
        let mut seen = HashSet::new();
        let mut stack = vec![tip];
        while let Some(sha) = stack.pop() {
            // Commits outside the map are pushed; the walk stops there.
            let Some(up) = parents.get(sha) else { continue };
            if seen.insert(sha) {
                map.entry(sha.to_string()).or_default().push(branch.clone());
                stack.extend(up.iter().copied());
            }
        }
    }
    map
}

/// The default branch first when the commit is on it, then one other; the rest as a count. JSON has them all.
fn branch_label(branches: &[String], default: Option<&str>) -> String {
    let mut ordered: Vec<&str> = branches.iter().map(String::as_str).collect();
    if let Some(i) = default.and_then(|d| ordered.iter().position(|b| *b == d)) {
        let first = ordered.remove(i);
        ordered.insert(0, first);
    }
    match ordered.len() {
        0..=2 => ordered.join(", "),
        n => format!("{}, {} +{} more", ordered[0], ordered[1], n - 2),
    }
}

fn render(report: &Report) -> String {
    let mut text = String::new();
    if report.total == 0 {
        text.push_str("No unpushed commits by you.\n");
        return text;
    }
    let repos = report.repos.len();
    let _ = writeln!(
        text,
        "{} unpushed commit{} in {repos} repositor{}; {} will count on GitHub after a push.",
        paint(BOLD, report.total),
        if report.total == 1 { "" } else { "s" },
        if repos == 1 { "y" } else { "ies" },
        paint(if report.counted > 0 { GOOD } else { BOLD }, report.counted),
    );
    for repo in &report.repos {
        let _ = write!(text, "\n{}  {}", paint(NAME, &repo.name), paint(DIM, &repo.repo));
        if let Some(branch) = &repo.default_branch {
            let _ = write!(text, "  {}", paint(DIM, format!("(default branch {branch})")));
        }
        text.push('\n');
        if let Some(reason) = &repo.not_counted {
            let _ = writeln!(text, "  {}", paint(WARN, format!("none count: {reason}")));
        }
        let states: Vec<String> = repo
            .commits
            .iter()
            .map(|c| match (&c.why_not, &repo.not_counted) {
                (None, _) => "counts".to_string(),
                // Already said once for the whole repository.
                (Some(_), Some(_)) => "won't count".to_string(),
                // The short form keeps the subject on screen; JSON has the full reason.
                (Some(why), None) => why.split_once(',').map_or(why.as_str(), |(short, _)| short).to_string(),
            })
            .collect();
        let labels: Vec<String> =
            repo.commits.iter().map(|c| branch_label(&c.branches, repo.default_branch.as_deref())).collect();
        let branch_width = labels.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        let state_width = states.iter().map(String::len).max().unwrap_or(0);
        for ((c, state), branches) in repo.commits.iter().zip(&states).zip(&labels) {
            let when = c.date.get(..16).unwrap_or(&c.date).replace('T', " ");
            let state_style = if c.counts { GOOD } else { BAD };
            let _ = writeln!(
                text,
                "  {}  {}  {}  {}  {}",
                paint(DIM, when),
                paint(SHA, &c.sha),
                pad(BRANCH, branches, branch_width),
                pad(state_style, state, state_width),
                c.subject
            );
        }
    }
    text
}
