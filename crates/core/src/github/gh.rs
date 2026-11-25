//! Talk to GitHub by shelling out to the authenticated `gh` CLI — the same
//! approach we use for `git`. Zero token handling when the user has `gh`.

use std::process::Command;

use crate::error::AppError;

fn gh_run(args: &[&str]) -> Result<String, AppError> {
    let mut cmd = Command::new("gh");
    cmd.args(args);
    suppress_console_window(&mut cmd);

    let output = cmd.output().map_err(|e| {
        AppError::GitSpawn(format!("gh: {e} (is the GitHub CLI installed?)"))
    })?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(AppError::Auth(if stderr.is_empty() {
            "gh command failed".into()
        } else {
            stderr
        }))
    }
}

/// True when `gh auth status` reports a logged-in account.
pub fn authenticated() -> bool {
    let mut cmd = Command::new("gh");
    cmd.args(["auth", "status"]);
    suppress_console_window(&mut cmd);
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}

/// The account `gh` is set to use for github.com, read from its local config (no network).
pub fn active_user() -> Option<String> {
    gh_run(&["config", "get", "user", "-h", "github.com"]).ok().map(|u| u.trim().to_string()).filter(|u| !u.is_empty())
}

/// Run a GraphQL query via `gh api graphql`. Returns the raw JSON string.
pub fn graphql(query: &str) -> Result<String, AppError> {
    let field = format!("query={query}");
    gh_run(&["api", "graphql", "-f", &field])
}

/// Like `graphql`, but keeps the response when gh exits non-zero because some fields had errors: GitHub still
/// answers the others in `data`.
pub fn graphql_partial(query: &str) -> Result<String, AppError> {
    let field = format!("query={query}");
    let mut cmd = Command::new("gh");
    cmd.args(["api", "graphql", "-f", &field]);
    suppress_console_window(&mut cmd);
    let output = cmd.output().map_err(|e| AppError::GitSpawn(format!("gh: {e} (is the GitHub CLI installed?)")))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim_end().to_string();
    if output.status.success() || stdout.starts_with('{') {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(AppError::Auth(if stderr.is_empty() { "gh command failed".into() } else { stderr }))
}

/// GET a REST endpoint via `gh api <path>`. Returns the raw JSON string.
pub fn api_get(path: &str) -> Result<String, AppError> {
    gh_run(&["api", path])
}

#[cfg(windows)]
fn suppress_console_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn suppress_console_window(_cmd: &mut Command) {}
