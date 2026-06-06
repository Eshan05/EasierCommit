use std::path::Path;

use crate::error::AppError;
use crate::git::{
    commit::{backdated_commit as do_commit, push as do_push, BackdatedCommit, CommitResult, PushArgs, PushResult},
    log::{commit_details as do_commit_details, git_log as do_log, Commit, CommitDetails},
    repo::{scan_repo as do_scan, RepoInfo},
    run::run_git,
};

/// Probe that git is installed and on PATH. Returns the version string.
#[tauri::command]
pub async fn git_available() -> Result<String, AppError> {
    tauri::async_runtime::spawn_blocking(|| run_git(Path::new("."), &["--version"]))
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}

/// Inspect a folder: confirm it's a git work tree and return branch/identity
/// info plus the working-tree changes available to commit.
#[tauri::command]
pub async fn scan_repo(path: String) -> Result<RepoInfo, AppError> {
    tauri::async_runtime::spawn_blocking(move || do_scan(&path))
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}

/// Stage the given files and commit them with a backdated author/committer date.
#[tauri::command]
pub async fn backdated_commit(args: BackdatedCommit) -> Result<CommitResult, AppError> {
    tauri::async_runtime::spawn_blocking(move || do_commit(args))
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}

/// Push the repo so the commits reach GitHub (and the heatmap can update).
#[tauri::command]
pub async fn push(args: PushArgs) -> Result<PushResult, AppError> {
    tauri::async_runtime::spawn_blocking(move || do_push(args))
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}

/// Paginated commit log (across all refs) for the graph view.
#[tauri::command]
pub async fn git_log(repo: String, limit: u32, skip: u32) -> Result<Vec<Commit>, AppError> {
    tauri::async_runtime::spawn_blocking(move || do_log(&repo, limit, skip))
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}

/// Files + line stats for one commit (lazy-loaded on hover/expand).
#[tauri::command]
pub async fn commit_details(repo: String, hash: String) -> Result<CommitDetails, AppError> {
    tauri::async_runtime::spawn_blocking(move || do_commit_details(&repo, &hash))
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}
