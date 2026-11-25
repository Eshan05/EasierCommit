use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

use easiercommit_core::activity::has_own_commits;
use easiercommit_core::config::Config;
use easiercommit_core::error::AppError;
use easiercommit_core::git::repo::repo_root;
use easiercommit_core::git::run::run_git;
use serde::Serialize;

use crate::gather::same_path;
use crate::output::Output;

#[derive(clap::Subcommand)]
pub enum Action {
    /// List the repositories the day and heatmap views include.
    List,
    /// Register repositories. Any folder inside a work tree works.
    Add {
        /// Defaults to the repository `-C` names, which is the current one unless given.
        #[arg(value_name = "PATH")]
        paths: Vec<String>,
        #[command(flatten)]
        at: crate::RepoArg,
    },
    /// Unregister what no longer needs to be registered: folders that are gone or are no longer repositories, and
    /// worktrees whose repository is registered (it already counts their branches). Nothing on disk is touched.
    Prune,
    /// Unregister repositories. Nothing on disk is touched.
    Remove {
        #[arg(required = true, value_name = "PATH")]
        paths: Vec<String>,
    },
    /// Find repositories under a folder, and register the ones with your commits with --add.
    /// Dependency and build folders (node_modules, vendor, virtualenvs, target, ...) are never searched.
    Scan {
        #[arg(default_value = ".", value_name = "DIR")]
        dir: String,
        /// How many folder levels to look down.
        #[arg(long, default_value_t = 3)]
        depth: u32,
        /// Register the repositories found that have at least one commit by you.
        #[arg(long)]
        add: bool,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    repos: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    added: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    removed: Vec<String>,
    /// Scan results; absent for other actions.
    #[serde(skip_serializing_if = "Option::is_none")]
    found: Option<Vec<String>>,
    /// Found repositories with no commit by you: someone else's clone, a tool's data. `--add` skips them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    not_yours: Vec<String>,
    /// Unregistered by prune, with why. Present (maybe empty) only for prune.
    #[serde(skip_serializing_if = "Option::is_none")]
    pruned: Option<Vec<Pruned>>,
    /// Found linked worktrees. Their branches live in the main repository, which counts them; `--add` skips them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    worktrees: Vec<Worktree>,
}

#[derive(Serialize)]
struct Pruned {
    path: String,
    reason: String,
}

#[derive(Serialize)]
struct Worktree {
    path: String,
    /// The main working tree, or the shared git folder of a bare repository.
    of: String,
}

pub fn run(repo: &str, action: Action, out: &Output) -> Result<(), AppError> {
    let mut config = Config::load()?;
    let mut report = Report { repos: Vec::new(), added: Vec::new(), removed: Vec::new(), found: None, not_yours: Vec::new(), pruned: None, worktrees: Vec::new() };
    match action {
        Action::List => {}
        Action::Add { paths, .. } => {
            let paths = if paths.is_empty() { vec![repo.to_string()] } else { paths };
            for path in paths {
                add(&mut config, repo_root(&path)?, &mut report.added);
            }
            config.save()?;
        }
        Action::Prune => {
            let registered = config.repos.clone();
            let mut pruned = Vec::new();
            for path in &registered {
                let reason = match repo_root(path) {
                    Err(_) if !Path::new(path).exists() => Some("the folder no longer exists".to_string()),
                    Err(_) => Some("no longer a git repository".to_string()),
                    Ok(root) => main_tree(&root)
                        .filter(|main| registered.iter().any(|r| same_path(r, main)))
                        .map(|main| format!("a worktree of {main}, which is registered and counts its branches")),
                };
                if let Some(reason) = reason {
                    pruned.push(Pruned { path: path.clone(), reason });
                }
            }
            if !pruned.is_empty() {
                config.repos.retain(|r| !pruned.iter().any(|p| &p.path == r));
                config.save()?;
            }
            report.pruned = Some(pruned);
        }
        Action::Remove { paths } => {
            for path in paths {
                // A deleted folder can still be unregistered, so fall back to the path as given.
                let root = repo_root(&path).unwrap_or(path.clone());
                let before = config.repos.len();
                config.repos.retain(|r| !same_path(r, &root) && !same_path(r, &path));
                if config.repos.len() == before {
                    return Err(AppError::Invalid(format!("not registered: {path}")));
                }
                report.removed.push(root);
            }
            config.save()?;
        }
        Action::Scan { dir, depth, add: register } => {
            let start = PathBuf::from(&dir);
            if !start.is_dir() {
                return Err(AppError::Invalid(format!("not a folder: {dir}")));
            }
            let mut found = Vec::new();
            find_repos(&start, depth, &mut found);
            let mut roots: Vec<String> = found.iter().filter_map(|p| repo_root(&p.to_string_lossy()).ok()).collect();
            roots.sort();
            roots.dedup();
            let checks = check_each(&roots, &config.emails);
            let mut repos = Vec::new();
            for (root, check) in roots.into_iter().zip(checks) {
                if let Some(of) = check.main_tree {
                    report.worktrees.push(Worktree { path: root, of });
                } else if !check.yours {
                    report.not_yours.push(root.clone());
                    repos.push(root);
                } else {
                    if register {
                        add(&mut config, root.clone(), &mut report.added);
                    }
                    repos.push(root);
                }
            }
            if register {
                config.save()?;
            }
            report.found = Some(repos);
        }
    }
    report.repos = config.repos.clone();
    out.emit(&report, || render(&report));
    Ok(())
}

fn add(config: &mut Config, root: String, added: &mut Vec<String>) {
    if !config.repos.iter().any(|r| same_path(r, &root)) {
        config.repos.push(root.clone());
        added.push(root);
    }
}

#[derive(Clone, Default)]
struct Check {
    /// Has at least one commit by you.
    yours: bool,
    /// For a linked worktree, the repository it belongs to.
    main_tree: Option<String>,
}

/// Checks each repo a few at a time: is it a linked worktree, and does it have a commit by you.
fn check_each(roots: &[String], emails: &[String]) -> Vec<Check> {
    let workers = thread::available_parallelism().map_or(4, |n| n.get()).min(8).min(roots.len().max(1));
    let next = AtomicUsize::new(0);
    let results = Mutex::new(vec![Check::default(); roots.len()]);
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(root) = roots.get(i) else { break };
                let check = match main_tree(root) {
                    Some(main) => Check { yours: false, main_tree: Some(main) },
                    None => Check { yours: has_own_commits(root, emails), main_tree: None },
                };
                results.lock().unwrap()[i] = check;
            });
        }
    });
    results.into_inner().unwrap()
}

/// For a linked worktree, the main working tree (or the shared git folder of a bare repository); `None` otherwise.
fn main_tree(root: &str) -> Option<String> {
    let top = Path::new(root);
    // A linked worktree has a `.git` file pointing into the main repository; a main working tree has a `.git` folder.
    if !top.join(".git").is_file() {
        return None;
    }
    let dirs = run_git(top, &["rev-parse", "--path-format=absolute", "--git-dir", "--git-common-dir"]).ok()?;
    let mut dirs = dirs.lines().map(|d| PathBuf::from(d.trim()));
    let (own, common) = (dirs.next()?, dirs.next()?);
    if own == common {
        // Submodules also have a `.git` file, but their git folder is their own, not shared with another tree.
        return None;
    }
    let main = if common.file_name().is_some_and(|n| n == ".git") { common.parent()?.to_path_buf() } else { common };
    Some(main.to_string_lossy().replace('\\', "/"))
}

/// Folders that hold installed dependencies or build output. Repos inside them belong to tools, not to you.
const SKIPPED: &[&str] = &[
    "node_modules", "bower_components", "jspm_packages", "vendor", "Pods", "Carthage", "__pycache__",
    "site-packages", "venv", "vcpkg_installed", "deps", "target", "dist", "build", "_build", "out",
];

fn is_skipped(path: &Path, name: &str) -> bool {
    // Hidden folders (.git, .venv, .cache, ...), known names, and any Python virtualenv whatever its name.
    name.starts_with('.') || SKIPPED.iter().any(|s| s.eq_ignore_ascii_case(name)) || path.join("pyvenv.cfg").is_file()
}

/// Folders holding a `.git` entry (folder or worktree file). Does not look inside repos or dependency folders.
fn find_repos(dir: &Path, depth: u32, found: &mut Vec<PathBuf>) {
    if dir.join(".git").exists() {
        found.push(dir.to_path_buf());
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !entry.file_type().is_ok_and(|t| t.is_dir()) || is_skipped(&entry.path(), &name) {
            continue;
        }
        {
            find_repos(&entry.path(), depth - 1, found);
        }
    }
}

fn render(report: &Report) -> String {
    use crate::style::{paint, BAD, DIM, GOOD};
    let mut text = String::new();
    if let Some(found) = &report.found {
        let _ = writeln!(text, "Found {} repositor{}:", found.len(), if found.len() == 1 { "y" } else { "ies" });
        for root in found {
            let line = if report.added.contains(root) {
                paint(GOOD, format!("+ {root}"))
            } else if report.repos.contains(root) {
                format!("= {root}")
            } else if report.not_yours.contains(root) {
                paint(DIM, format!("- {root}"))
            } else {
                format!("  {root}")
            };
            let _ = writeln!(text, "  {line}");
        }
        if !report.not_yours.is_empty() {
            let _ = writeln!(text, "{} have no commit by you (-) and are never added.", report.not_yours.len());
        }
        if !report.worktrees.is_empty() {
            text.push_str("Worktrees, counted through the repository they belong to and never added:\n");
            for tree in &report.worktrees {
                let _ = writeln!(text, "    {}  {}", paint(DIM, &tree.path), paint(DIM, format!("(of {})", tree.of)));
            }
        }
        let addable = found.iter().any(|f| !report.repos.contains(f) && !report.not_yours.contains(f));
        if report.added.is_empty() && addable {
            text.push_str("Run again with --add to register the ones with your commits.\n");
        }
        return text;
    }
    for root in &report.added {
        let _ = writeln!(text, "{} {root}", paint(GOOD, "Added"));
    }
    for root in &report.removed {
        let _ = writeln!(text, "{} {root}", paint(BAD, "Removed"));
    }
    if let Some(pruned) = &report.pruned {
        for p in pruned {
            let _ = writeln!(text, "{} {}: {}", paint(BAD, "Removed"), p.path, paint(DIM, &p.reason));
        }
        if pruned.is_empty() {
            text.push_str("Nothing to prune: every registered repository exists and none is a worktree of another.
");
        }
        return text;
    }
    if report.repos.is_empty() {
        text.push_str("No repositories registered. Add some with `ec repos add <path>` or `ec repos scan <dir> --add`.\n");
    } else if report.added.is_empty() && report.removed.is_empty() {
        for root in &report.repos {
            let _ = writeln!(text, "{root}");
        }
    }
    text
}
