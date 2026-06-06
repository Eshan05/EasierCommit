use std::path::Path;
use std::process::Command;

use crate::error::AppError;

/// Run `git <args>` inside `repo`, returning trimmed stdout. On failure the
/// error carries git's stderr verbatim.
pub fn run_git(repo: &Path, args: &[&str]) -> Result<String, AppError> {
    run_git_with_env(repo, args, &[])
}

/// Like [`run_git`] but with extra environment variables (used to backdate
/// commits via `GIT_AUTHOR_DATE` / `GIT_COMMITTER_DATE`).
pub fn run_git_with_env(
    repo: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<String, AppError> {
    let mut cmd = Command::new("git");
    cmd.current_dir(repo);
    cmd.args(args);
    // Never block on an interactive prompt or open a pager from a GUI app.
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.env("GIT_PAGER", "cat");
    cmd.env("GIT_OPTIONAL_LOCKS", "0");
    for (k, v) in envs {
        cmd.env(k, v);
    }
    suppress_console_window(&mut cmd);

    let output = cmd
        .output()
        .map_err(|e| AppError::GitSpawn(e.to_string()))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let msg = if stderr.is_empty() {
            format!("git exited with status {}", output.status)
        } else {
            stderr
        };
        Err(AppError::Git(msg))
    }
}

/// Convenience: turn owned arg vectors into the `&[&str]` the runners expect.
pub fn to_refs(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

/// On Windows, spawning a child process from a GUI app flashes a console
/// window. `CREATE_NO_WINDOW` keeps it hidden. No-op elsewhere.
#[cfg(windows)]
fn suppress_console_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn suppress_console_window(_cmd: &mut Command) {}
