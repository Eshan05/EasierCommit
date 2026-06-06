use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

use super::run::{run_git, run_git_with_env, to_refs};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackdatedCommit {
    pub repo: String,
    /// Paths (relative to the repo root) to stage and commit.
    pub files: Vec<String>,
    pub message: String,
    /// Git-parseable date string. The frontend sends ISO-8601 with offset,
    /// e.g. "2024-03-10T14:30:00+05:30". Applied to BOTH author and committer
    /// dates so the commit lands on the chosen day everywhere.
    pub date: String,
    /// Optional author override ("Name <email>" is assembled from the two).
    pub author_name: Option<String>,
    pub author_email: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitResult {
    /// Short sha of the new commit.
    pub commit: String,
    pub branch: Option<String>,
}

pub fn backdated_commit(args: BackdatedCommit) -> Result<CommitResult, AppError> {
    let repo = PathBuf::from(&args.repo);

    if args.message.trim().is_empty() {
        return Err(AppError::Invalid("commit message is empty".into()));
    }
    if args.files.is_empty() {
        return Err(AppError::Invalid("no files selected".into()));
    }
    if args.date.trim().is_empty() {
        return Err(AppError::Invalid("no date provided".into()));
    }

    // Stage exactly the selected paths (handles modified, new, and deleted).
    let mut add: Vec<String> = vec!["add".into(), "--".into()];
    add.extend(args.files.iter().cloned());
    run_git(&repo, &to_refs(&add))?;

    // Scope the commit to the same pathspec so unrelated already-staged
    // changes don't get swept into this backdated commit.
    let mut commit: Vec<String> = vec!["commit".into(), "-m".into(), args.message.clone()];
    if let (Some(name), Some(email)) = (&args.author_name, &args.author_email) {
        if !name.is_empty() && !email.is_empty() {
            commit.push("--author".into());
            commit.push(format!("{name} <{email}>"));
        }
    }
    commit.push("--".into());
    commit.extend(args.files.iter().cloned());

    let envs = [
        ("GIT_AUTHOR_DATE", args.date.as_str()),
        ("GIT_COMMITTER_DATE", args.date.as_str()),
    ];
    run_git_with_env(&repo, &to_refs(&commit), &envs)?;

    let commit_sha = run_git(&repo, &["rev-parse", "--short", "HEAD"])?;
    let branch = run_git(&repo, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok()
        .filter(|s| s != "HEAD" && !s.is_empty());

    Ok(CommitResult {
        commit: commit_sha,
        branch,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PushArgs {
    pub repo: String,
    pub remote: Option<String>,
    pub branch: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PushResult {
    /// git's stderr/stdout summary (push reports progress on stderr).
    pub output: String,
}

pub fn push(args: PushArgs) -> Result<PushResult, AppError> {
    let repo = PathBuf::from(&args.repo);
    let mut a: Vec<String> = vec!["push".into()];
    if let Some(remote) = args.remote.filter(|s| !s.is_empty()) {
        a.push(remote);
        if let Some(branch) = args.branch.filter(|s| !s.is_empty()) {
            a.push(branch);
        }
    }
    // `--porcelain` gives a machine-stable summary line we can surface.
    a.push("--porcelain".into());
    let output = run_git_with_env(&repo, &to_refs(&a), &[])?;
    Ok(PushResult { output })
}
