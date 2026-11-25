//! Runs the real `ec` binary against throwaway repositories, with the user's git config shut out.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

struct Repo {
    dir: PathBuf,
    config: PathBuf,
    /// EasierCommit's settings and caches for this test only.
    home: PathBuf,
}

impl Repo {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let base = std::env::temp_dir().join(format!(
            "ec-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&base);
        let dir = base.join("repo");
        fs::create_dir_all(&dir).unwrap();
        let config = base.join("gitconfig");
        fs::write(&config, "[user]\n\tname = Test\n\temail = test@example.test\n[core]\n\tautocrlf = false\n[commit]\n\tgpgsign = false\n[init]\n\tdefaultBranch = main\n").unwrap();
        let repo = Repo { dir, config, home: base.join("ec-home") };
        repo.git(&["init", "-q"]);
        repo.write("tracked.txt", "one\n");
        repo.git(&["add", "tracked.txt"]);
        repo.git(&["commit", "-q", "-m", "Initial"]);
        repo
    }

    fn isolate(&self, command: &mut Command) {
        command
            .current_dir(&self.dir)
            .env("GIT_CONFIG_GLOBAL", &self.config)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("EASIERCOMMIT_HOME", &self.home)
            .env("EASIERCOMMIT_OFFLINE", "1");
    }

    fn git(&self, args: &[&str]) -> String {
        let mut command = Command::new("git");
        command.args(args);
        self.isolate(&mut command);
        let output = command.output().unwrap();
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    fn ec(&self, args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ec"));
        command.args(args);
        self.isolate(&mut command);
        command.output().unwrap()
    }

    fn ec_json(&self, args: &[&str]) -> (i32, Value) {
        let mut all = vec!["--json"];
        all.extend_from_slice(args);
        let output = self.ec(&all);
        let json = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|e| panic!("stdout is not JSON ({e}): {}", String::from_utf8_lossy(&output.stdout)));
        (output.status.code().unwrap(), json)
    }

    fn write(&self, path: &str, contents: &str) {
        let file = self.dir.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents).unwrap();
    }

    /// Adds a bare `origin` and pushes main, so later commits on main count once pushed.
    fn with_remote(self) -> Self {
        let remote = self.dir.parent().unwrap().join("remote.git");
        self.git(&["init", "-q", "--bare", remote.to_str().unwrap()]);
        self.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
        self.git(&["push", "-q", "-u", "origin", "main"]);
        self
    }

    /// A second repository next to this one, sharing its git config and EasierCommit home.
    fn sibling(&self, name: &str) -> PathBuf {
        let dir = self.dir.parent().unwrap().join(name);
        fs::create_dir_all(&dir).unwrap();
        let run = |args: &[&str]| {
            let mut command = Command::new("git");
            command.args(args);
            self.isolate(&mut command);
            command.current_dir(&dir);
            assert!(command.output().unwrap().status.success(), "git {args:?}");
        };
        run(&["init", "-q"]);
        fs::write(dir.join("a.txt"), "a\n").unwrap();
        run(&["add", "a.txt"]);
        run(&["commit", "-q", "-m", "Sibling"]);
        dir
    }

    fn commit_at(&self, file: &str, date: &str) -> (i32, Value) {
        self.write(file, &format!("{file} {date}\n"));
        self.ec_json(&["commit", "-m", &format!("Change {file}"), "--at", date, file])
    }

    fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.dir.parent().unwrap_or(Path::new("")));
    }
}

const DATE: &str = "2026-11-23T18:30:00+05:30";

#[test]
fn status_lists_modified_and_untracked_files_with_line_counts() {
    let repo = Repo::new();
    repo.write("tracked.txt", "one\ntwo\n");
    repo.write("notes/new.txt", "a\nb\nc\n");
    let (code, json) = repo.ec_json(&["status"]);
    assert_eq!(code, 0);
    assert_eq!(json["currentBranch"], "main");
    let changes = json["changes"].as_array().unwrap();
    let find = |path: &str| changes.iter().find(|c| c["path"] == path).unwrap_or_else(|| panic!("{path} missing: {json}"));
    assert_eq!(find("tracked.txt")["worktreeStatus"], "M");
    assert_eq!(find("tracked.txt")["additions"], 1);
    assert_eq!(find("notes/new.txt")["untracked"], true);
    assert_eq!(find("notes/new.txt")["additions"], 3);
}

#[test]
fn status_works_from_a_subfolder() {
    let repo = Repo::new();
    repo.write("sub/deep/file.txt", "x\n");
    let sub = repo.dir.join("sub/deep");
    let (code, json) = repo.ec_json(&["-C", sub.to_str().unwrap(), "status"]);
    assert_eq!(code, 0);
    assert_eq!(json["changes"][0]["path"], "sub/deep/file.txt");
}

#[test]
fn commit_backdates_both_dates_and_takes_only_the_named_files() {
    let repo = Repo::new();
    repo.write("tracked.txt", "one\ntwo\n");
    repo.write("other.txt", "left alone\n");
    let (code, json) = repo.ec_json(&["commit", "-m", "Add line two", "--at", DATE, "tracked.txt"]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(json["dryRun"], false);
    assert_eq!(json["branch"], "main");
    assert_eq!(json["commit"].as_str().unwrap(), repo.git(&["rev-parse", "--short", "HEAD"]));

    let dates = repo.git(&["log", "-1", "--format=%aI %cI %s"]);
    assert_eq!(dates, format!("{DATE} {DATE} Add line two"));
    assert_eq!(repo.git(&["show", "--name-only", "--format=", "HEAD"]), "tracked.txt");
    assert_eq!(repo.git(&["status", "--porcelain"]), "?? other.txt");
}

#[test]
fn commit_with_author_override_sets_the_author_only() {
    let repo = Repo::new();
    repo.write("tracked.txt", "changed\n");
    let (code, json) = repo.ec_json(&[
        "commit", "-m", "Authored", "--at", DATE, "--author-name", "Someone", "--author-email", "someone@example.test", "tracked.txt",
    ]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(repo.git(&["log", "-1", "--format=%an <%ae> / %cn"]), "Someone <someone@example.test> / Test");
}

#[test]
fn dry_run_reports_the_files_and_changes_nothing() {
    let repo = Repo::new();
    repo.write("tracked.txt", "one\ntwo\n");
    repo.write("fresh.txt", "new\n");
    let before = repo.head();
    let (code, json) = repo.ec_json(&["commit", "--dry-run", "-m", "Not yet", "--at", DATE, "tracked.txt", "fresh.txt"]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(json["dryRun"], true);
    assert!(json["commit"].is_null());
    assert_eq!(json["files"], serde_json::json!([{ "path": "tracked.txt", "status": " M" }, { "path": "fresh.txt", "status": "??" }]));
    assert_eq!(repo.head(), before);
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "");
}

#[test]
fn naming_a_file_without_changes_is_refused_before_anything_is_staged() {
    let repo = Repo::new();
    repo.write("tracked.txt", "one\ntwo\n");
    let before = repo.head();
    let (code, json) = repo.ec_json(&["commit", "-m", "Typo", "--at", DATE, "tracked.txt", "missing.txt"]);
    assert_eq!(code, 3);
    assert_eq!(json["error"]["kind"], "invalid");
    assert!(json["error"]["message"].as_str().unwrap().contains("missing.txt"));
    assert_eq!(repo.head(), before);
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "");
}

#[test]
fn an_empty_message_is_invalid() {
    let repo = Repo::new();
    repo.write("tracked.txt", "changed\n");
    let (code, json) = repo.ec_json(&["commit", "-m", "  ", "--at", DATE, "tracked.txt"]);
    assert_eq!(code, 3);
    assert_eq!(json["error"]["kind"], "invalid");
}

#[test]
fn an_unreadable_date_is_invalid_and_commits_nothing() {
    let repo = Repo::new();
    repo.write("tracked.txt", "changed\n");
    let before = repo.head();
    let (code, json) = repo.ec_json(&["commit", "--dry-run", "-m", "Bad date", "--at", "not a date", "tracked.txt"]);
    assert_eq!(code, 3, "{json}");
    assert_eq!(json["error"]["kind"], "invalid");
    let (code, json) = repo.ec_json(&["commit", "-m", "Bad date", "--at", "2026-11-23", "tracked.txt"]);
    assert_eq!(code, 3, "{json}");
    assert_eq!(repo.head(), before);
}

#[test]
fn a_folder_outside_any_repository_is_reported() {
    let repo = Repo::new();
    let outside = repo.dir.parent().unwrap().join("plain");
    fs::create_dir_all(&outside).unwrap();
    let (code, json) = repo.ec_json(&["-C", outside.to_str().unwrap(), "status"]);
    assert_eq!(code, 4);
    assert_eq!(json["error"]["kind"], "not_a_repo");
}

#[test]
fn text_mode_prints_a_summary_and_errors_on_stderr() {
    let repo = Repo::new();
    repo.write("tracked.txt", "changed\n");
    let output = repo.ec(&["commit", "-m", "Text", "--at", DATE, "tracked.txt"]);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("Committed "), "{stdout}");
    assert!(stdout.contains("on main: 1 file, dated 2026-11-23T18:30:00+05:30"), "{stdout}");

    let failed = repo.ec(&["commit", "-m", "Again", "--at", DATE, "tracked.txt"]);
    assert_eq!(failed.status.code(), Some(3));
    assert!(failed.stdout.is_empty());
    assert!(String::from_utf8_lossy(&failed.stderr).starts_with("ec: invalid input: no changes to commit in: tracked.txt"));
}

#[test]
fn a_date_without_an_offset_is_local_time() {
    let repo = Repo::new();
    repo.write("tracked.txt", "changed\n");
    let (code, json) = repo.ec_json(&["commit", "-m", "Local", "--at", "2026-11-23T18:30", "tracked.txt"]);
    assert_eq!(code, 0, "{json}");
    assert!(repo.git(&["log", "-1", "--format=%aI"]).starts_with("2026-11-23T18:30:00"));
}

#[test]
fn day_counts_commits_across_registered_repos_and_what_a_push_adds() {
    let repo = Repo::new().with_remote();
    let other = repo.sibling("other");
    let (code, json) = repo.ec_json(&["repos", "add", other.to_str().unwrap()]);
    assert_eq!(code, 0, "{json}");

    assert_eq!(repo.commit_at("tracked.txt", DATE).0, 0);
    fs::write(other.join("b.txt"), "b\n").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ec"));
    command.args(["--json", "commit", "-m", "Elsewhere", "--at", "2026-11-23T09:00:00+05:30", "b.txt"]);
    repo.isolate(&mut command);
    let output = command.current_dir(&other).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));

    let (code, day) = repo.ec_json(&["day", "2026-11-23"]);
    assert_eq!(code, 0, "{day}");
    assert_eq!(day["source"], "local");
    assert_eq!(day["base"], 0);
    assert_eq!(day["unpushed"], 2);
    // Only main of a repo with a remote reaches GitHub on push; `other` has no remote.
    assert_eq!(day["unpushedCounted"], 1);
    assert_eq!(day["afterPush"], 1);
    assert_eq!(day["remaining"], 24);
    let repos: Vec<&str> = day["commits"].as_array().unwrap().iter().map(|c| c["repo"].as_str().unwrap()).collect();
    assert_eq!(repos, ["other", "repo"], "sorted by time: {day}");

    repo.git(&["push", "-q"]);
    let (_, day) = repo.ec_json(&["day", "2026-11-23"]);
    let counts = (day["base"].as_i64(), day["unpushed"].as_i64(), day["afterPush"].as_i64());
    assert_eq!(counts, (Some(1), Some(1), Some(1)), "{day}");
}

#[test]
fn commits_past_the_daily_limit_are_refused_unless_allowed() {
    let repo = Repo::new().with_remote();
    let (code, json) = repo.ec_json(&["config", "set", "max-per-day", "2"]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(json["config"]["max_per_day"], 2);

    let (code, first) = repo.commit_at("a.txt", DATE);
    assert_eq!(code, 0, "{first}");
    assert_eq!(first["limit"], serde_json::json!({ "day": "2026-11-23", "count": 1, "max": 2, "source": "local" }));
    assert_eq!(repo.commit_at("b.txt", DATE).0, 0);

    let before = repo.head();
    let (code, refused) = repo.commit_at("c.txt", DATE);
    assert_eq!(code, 6, "{refused}");
    assert_eq!(refused["error"]["kind"], "limit");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.contains("2026-11-23 would reach 3"), "{message}");
    assert!(message.contains("days with room: 2026-11-22 (2 free)"), "{message}");
    assert_eq!(repo.head(), before);

    let (code, json) = repo.ec_json(&["commit", "-m", "Anyway", "--at", DATE, "--over-limit", "c.txt"]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(json["limit"]["count"], 3);
}

#[test]
fn commits_past_the_warning_go_through_with_a_warning() {
    let repo = Repo::new().with_remote();
    assert_eq!(repo.ec_json(&["config", "set", "max-per-day", "3"]).0, 0);
    let (code, json) = repo.ec_json(&["config", "set", "warn-per-day", "1"]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(json["config"]["warn_per_day"], 1);
    let (code, json) = repo.ec_json(&["config", "set", "warn-per-day", "3"]);
    assert_ne!(code, 0, "the warning must stay below the limit: {json}");

    let (code, first) = repo.commit_at("a.txt", DATE);
    assert_eq!(code, 0, "{first}");
    assert_eq!(first["limit"], serde_json::json!({ "day": "2026-11-23", "count": 1, "max": 3, "warn": 1, "source": "local" }));

    let (code, second) = repo.commit_at("b.txt", DATE);
    assert_eq!(code, 0, "past the warning still commits: {second}");
    assert_eq!(second["limit"]["overWarning"], true);
    let warning = second["warnings"][0].as_str().unwrap_or_default();
    assert!(warning.contains("past the warning of 1; 1 left before the limit of 3"), "{second}");

    let (_, day) = repo.ec_json(&["day", "2026-11-23"]);
    assert_eq!((day["warnPerDay"].as_u64(), day["overWarning"].as_bool()), (Some(1), Some(true)), "{day}");
    let (_, map) = repo.ec_json(&["heatmap", "--around", "2026-11-23", "--days", "1"]);
    assert_eq!(map["overWarningDays"], serde_json::json!(["2026-11-23"]), "{map}");

    assert_eq!(repo.commit_at("c.txt", DATE).0, 0);
    let (code, refused) = repo.commit_at("d.txt", DATE);
    assert_eq!((code, refused["error"]["kind"].as_str()), (6, Some("limit")), "the limit still refuses: {refused}");
}

#[test]
fn heatmap_draws_the_window_as_data_svg_and_html() {
    let repo = Repo::new().with_remote();
    assert_eq!(repo.commit_at("a.txt", DATE).0, 0);
    assert_eq!(repo.commit_at("b.txt", DATE).0, 0);

    let (code, map) = repo.ec_json(&["heatmap", "--around", "2026-11-23", "--days", "3"]);
    assert_eq!(code, 0, "{map}");
    assert_eq!((map["from"].as_str(), map["to"].as_str()), (Some("2026-11-20"), Some("2026-11-26")));
    let days = map["days"].as_array().unwrap();
    assert_eq!(days.len(), 7);
    let day = &days[3];
    assert_eq!(day["date"], "2026-11-23");
    assert_eq!(day["weekday"], 1);
    let counts = (day["base"].as_i64(), day["afterPush"].as_i64(), day["levelAfterPush"].as_u64());
    assert_eq!(counts, (Some(0), Some(2), Some(2)), "{day}");
    assert_eq!(map["totals"]["unpushedCounted"], 2);

    let toml = repo.ec(&["heatmap", "--from", "2026-11-20", "--to", "2026-11-26", "--format", "toml"]);
    let text = String::from_utf8_lossy(&toml.stdout);
    assert!(text.contains("maxPerDay = 25") && text.contains("[[days]]"), "{text}");
    assert!(String::from_utf8_lossy(&toml.stderr).contains("--format html"), "data on stdout carries a hint for showing it");

    let svg = repo.ec(&["heatmap", "--around", "2026-11-23", "--days", "3", "--format", "svg"]);
    let svg = String::from_utf8_lossy(&svg.stdout);
    assert!(svg.starts_with("<svg"), "{svg}");
    assert!(svg.contains("class=\"n0 p2 x\"") && svg.contains("data-date=\"2026-11-23\""), "{svg}");

    let file = repo.home.join("out/heatmap.html");
    let output = repo.ec(&["heatmap", "--year", "2026", "-o", file.to_str().unwrap()]);
    assert!(output.status.success());
    let html = fs::read_to_string(&file).unwrap();
    assert!(html.starts_with("<!doctype html>") && html.contains("<svg"), "the extension picks html");
}

#[test]
fn a_second_worktree_of_a_registered_repo_is_counted_once() {
    let repo = Repo::new().with_remote();
    assert_eq!(repo.ec_json(&["repos", "add", repo.dir.to_str().unwrap()]).0, 0);
    assert_eq!(repo.commit_at("a.txt", DATE).0, 0);
    let second = repo.dir.parent().unwrap().join("second");
    repo.git(&["worktree", "add", "-q", "-b", "side", second.to_str().unwrap()]);

    let (code, day) = repo.ec_json(&["-C", second.to_str().unwrap(), "day", "2026-11-23"]);
    assert_eq!(code, 0, "{day}");
    assert_eq!((day["unpushed"].as_i64(), day["afterPush"].as_i64()), (Some(1), Some(1)), "{day}");
}

#[test]
fn adding_a_remote_updates_what_counts_after_push() {
    let repo = Repo::new();
    assert_eq!(repo.commit_at("a.txt", DATE).0, 0);
    let (_, day) = repo.ec_json(&["day", "2026-11-23"]);
    assert_eq!(day["unpushedCounted"], 0, "no remote, nothing reaches GitHub: {day}");

    // No ref moves: the remote has never been fetched.
    let remote = repo.dir.parent().unwrap().join("remote.git");
    repo.git(&["init", "-q", "--bare", remote.to_str().unwrap()]);
    repo.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
    let (_, day) = repo.ec_json(&["day", "2026-11-23"]);
    assert_eq!(day["unpushedCounted"], 1, "{day}");
}

#[test]
fn repos_add_without_a_path_registers_the_current_repo() {
    let repo = Repo::new();
    let (code, json) = repo.ec_json(&["repos", "add"]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(json["added"].as_array().unwrap().len(), 1, "{json}");
}

#[test]
fn day_has_no_picture_formats() {
    let repo = Repo::new();
    let (code, json) = repo.ec_json(&["day", "-o", "day.svg"]);
    assert_eq!(code, 3, "{json}");
    assert!(json["error"]["message"].as_str().unwrap().contains("ec heatmap"), "{json}");
    assert_eq!(repo.ec(&["day", "--format", "html"]).status.code(), Some(2), "not a value clap accepts");
}

#[test]
fn a_repo_only_heatmap_counts_just_that_repo_without_the_limit() {
    let repo = Repo::new().with_remote();
    let other = repo.sibling("other");
    assert_eq!(repo.ec_json(&["repos", "add", other.to_str().unwrap()]).0, 0);
    assert_eq!(repo.commit_at("a.txt", DATE).0, 0);
    fs::write(other.join("b.txt"), "b\n").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ec"));
    command.args(["commit", "-m", "Elsewhere", "--at", DATE, "b.txt"]);
    repo.isolate(&mut command);
    assert!(command.current_dir(&other).output().unwrap().status.success());

    let args = ["heatmap", "--from", "2026-11-23", "--to", "2026-11-23"];
    let (_, all) = repo.ec_json(&args);
    assert_eq!(all["totals"]["unpushed"], 2, "{all}");

    let (code, one) = repo.ec_json(&[&args[..], &["--only-repo"]].concat());
    assert_eq!(code, 0, "{one}");
    assert_eq!(one["repo"], "repo");
    assert_eq!(one["source"], "local");
    assert_eq!(one["maxPerDay"], 0, "the limit covers every repo, so it is off here");
    assert_eq!((one["totals"]["unpushed"].as_i64(), one["days"][0]["afterPush"].as_i64()), (Some(1), Some(1)), "{one}");

    let outside = repo.dir.parent().unwrap().join("plain");
    fs::create_dir_all(&outside).unwrap();
    assert_eq!(repo.ec_json(&["-C", outside.to_str().unwrap(), "heatmap", "--only-repo"]).0, 4);
}

#[test]
fn scan_never_searches_dependency_folders_and_adds_only_your_repos() {
    let repo = Repo::new();
    let parent = repo.dir.parent().unwrap();
    // Someone else's clone: every commit has another author.
    let theirs = repo.sibling("theirs");
    let mut command = Command::new("git");
    command.args(["commit", "-q", "--amend", "--reset-author", "--no-edit"]);
    repo.isolate(&mut command);
    command.current_dir(&theirs).env("GIT_AUTHOR_NAME", "Other").env("GIT_AUTHOR_EMAIL", "other@example.test");
    assert!(command.output().unwrap().status.success());
    // Repos inside dependency folders and a virtualenv with an unusual name.
    for nested in ["node_modules/pkg", "vendor/lib", "py/myenv/src/pkg"] {
        fs::create_dir_all(parent.join(nested).join(".git")).unwrap();
    }
    fs::write(parent.join("py/myenv/pyvenv.cfg"), "home = x\n").unwrap();

    let (code, json) = repo.ec_json(&["repos", "scan", parent.to_str().unwrap(), "--depth", "4", "--add"]);
    assert_eq!(code, 0, "{json}");
    let names = |key: &str| -> Vec<String> {
        json[key].as_array().unwrap().iter().map(|p| p.as_str().unwrap().rsplit('/').next().unwrap().to_string()).collect()
    };
    assert_eq!(names("found"), ["repo", "theirs"], "{json}");
    assert_eq!(names("notYours"), ["theirs"], "{json}");
    assert_eq!(names("added"), ["repo"], "{json}");
}

#[test]
fn scan_reports_worktrees_under_their_repository_and_never_adds_them() {
    let repo = Repo::new();
    let parent = repo.dir.parent().unwrap();
    repo.git(&["worktree", "add", "-q", "-b", "side", parent.join("repo-side").to_str().unwrap()]);

    let (code, json) = repo.ec_json(&["repos", "scan", parent.to_str().unwrap(), "--add"]);
    assert_eq!(code, 0, "{json}");
    let found: Vec<&str> = json["found"].as_array().unwrap().iter().map(|p| p.as_str().unwrap()).collect();
    assert!(found.len() == 1 && found[0].ends_with("/repo"), "{json}");
    assert_eq!(json["added"], json["found"], "{json}");
    let tree = &json["worktrees"][0];
    assert!(tree["path"].as_str().unwrap().ends_with("/repo-side"), "{json}");
    assert!(tree["of"].as_str().unwrap().ends_with("/repo"), "{json}");
}

#[test]
fn dash_c_works_before_or_after_the_command_and_only_where_it_means_something() {
    let repo = Repo::new();
    let outside = repo.dir.parent().unwrap().join("plain");
    fs::create_dir_all(&outside).unwrap();
    let dir = repo.dir.to_str().unwrap();
    let run = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ec"));
        repo.isolate(&mut command);
        command.current_dir(&outside).arg("--json").args(args).output().unwrap().status.code().unwrap()
    };
    assert_eq!(run(&["-C", dir, "status"]), 0);
    assert_eq!(run(&["status", "-C", dir]), 0);
    assert_eq!(run(&["heatmap", "--only-repo", "-C", dir]), 0);
    assert_eq!(run(&["repos", "add", "-C", dir]), 0);
    assert_eq!(run(&["-C", dir, "config", "show"]), 3, "accepted but ignored would mislead");
    assert_eq!(run(&["config", "show", "-C", dir]), 2, "not an option of config");
    assert_eq!(run(&["repos", "list", "-C", dir]), 2);
}

#[test]
fn heatmap_windows_must_make_sense() {
    let repo = Repo::new();
    let (code, json) = repo.ec_json(&["heatmap", "--from", "2026-11-23", "--to", "2026-11-01"]);
    assert_eq!(code, 3, "{json}");
    assert_eq!(json["error"]["kind"], "invalid");
    let (code, _) = repo.ec_json(&["heatmap", "--from", "2020-01-01", "--to", "2026-01-01"]);
    assert_eq!(code, 3);
}

#[test]
fn repos_can_be_scanned_added_and_removed() {
    let repo = Repo::new();
    let other = repo.sibling("other");
    let parent = repo.dir.parent().unwrap();
    let (code, json) = repo.ec_json(&["repos", "scan", parent.to_str().unwrap()]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(json["found"].as_array().unwrap().len(), 2, "{json}");
    assert_eq!(json["repos"], serde_json::json!([]), "scan alone registers nothing");

    let (_, json) = repo.ec_json(&["repos", "scan", parent.to_str().unwrap(), "--add"]);
    assert_eq!(json["added"].as_array().unwrap().len(), 2, "{json}");
    let (_, json) = repo.ec_json(&["repos", "add", other.to_str().unwrap()]);
    assert_eq!(json["repos"].as_array().unwrap().len(), 2, "adding twice changes nothing: {json}");

    let (code, json) = repo.ec_json(&["repos", "remove", other.to_str().unwrap()]);
    assert_eq!(code, 0, "{json}");
    assert_eq!(json["repos"].as_array().unwrap().len(), 1, "{json}");
    let (code, _) = repo.ec_json(&["repos", "remove", other.to_str().unwrap()]);
    assert_eq!(code, 3);
}

#[test]
fn unpushed_lists_each_commit_with_its_branches_and_whether_it_counts() {
    let repo = Repo::new().with_remote();
    assert_eq!(repo.commit_at("main.txt", DATE).0, 0);
    repo.git(&["switch", "-q", "-c", "draft"]);
    assert_eq!(repo.commit_at("draft.txt", "2026-11-22T10:00:00+05:30").0, 0);

    let (code, json) = repo.ec_json(&["unpushed"]);
    assert_eq!(code, 0, "{json}");
    assert_eq!((json["total"].as_u64(), json["counted"].as_u64()), (Some(2), Some(1)), "{json}");
    let commits = json["repos"][0]["commits"].as_array().unwrap();
    let on_main = commits.iter().find(|c| c["subject"] == "Change main.txt").unwrap();
    assert_eq!(on_main["counts"], true, "{json}");
    assert_eq!(on_main["branches"], serde_json::json!(["draft", "main"]), "{json}");
    let draft = commits.iter().find(|c| c["subject"] == "Change draft.txt").unwrap();
    assert_eq!(draft["counts"], false);
    assert_eq!(draft["whyNot"], "not on main, the default branch", "{json}");
}

#[test]
fn pushes_to_another_host_never_count() {
    let repo = Repo::new().with_remote();
    assert_eq!(repo.commit_at("a.txt", DATE).0, 0);
    repo.git(&["remote", "set-url", "origin", "https://gitlab.com/someone/project.git"]);

    let (_, json) = repo.ec_json(&["unpushed"]);
    assert_eq!(json["counted"], 0, "{json}");
    assert_eq!(json["repos"][0]["notCounted"], "pushes to gitlab.com, not GitHub", "{json}");
    let (_, day) = repo.ec_json(&["day", "2026-11-23"]);
    assert_eq!(day["unpushedCounted"], 0, "{day}");
}

#[test]
fn pushes_to_a_known_fork_do_not_count() {
    let repo = Repo::new().with_remote();
    assert_eq!(repo.commit_at("a.txt", DATE).0, 0);
    repo.git(&["remote", "set-url", "origin", "git@github.com:Me/Project.git"]);
    // What an earlier online run learned; offline runs read it without asking GitHub.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let cache = repo.home.join("cache").join("github");
    fs::create_dir_all(&cache).unwrap();
    let entry = serde_json::json!({"version": 1, "repos": {"me/project": {"found": true, "fork_of": "upstream/project", "checked": now}}});
    fs::write(cache.join("repos.json"), entry.to_string()).unwrap();

    let (_, json) = repo.ec_json(&["unpushed"]);
    assert_eq!(json["counted"], 0, "{json}");
    assert_eq!(
        json["repos"][0]["notCounted"],
        "Me/Project is a fork of upstream/project; commits count once merged there",
        "{json}"
    );
}

#[test]
fn prune_unregisters_missing_folders_and_worktrees_of_registered_repos() {
    let repo = Repo::new();
    let parent = repo.dir.parent().unwrap();
    let gone = repo.sibling("gone");
    let side = parent.join("repo-side");
    repo.git(&["worktree", "add", "-q", "-b", "side", side.to_str().unwrap()]);
    for path in [repo.dir.as_path(), gone.as_path(), side.as_path()] {
        assert_eq!(repo.ec_json(&["repos", "add", path.to_str().unwrap()]).0, 0);
    }
    fs::remove_dir_all(&gone).unwrap();

    let (code, json) = repo.ec_json(&["repos", "prune"]);
    assert_eq!(code, 0, "{json}");
    let reasons: Vec<&str> = json["pruned"].as_array().unwrap().iter().map(|p| p["reason"].as_str().unwrap()).collect();
    assert_eq!(reasons.len(), 2, "{json}");
    assert!(reasons.iter().any(|r| r.contains("no longer exists")), "{json}");
    assert!(reasons.iter().any(|r| r.starts_with("a worktree of")), "{json}");
    assert_eq!(json["repos"].as_array().unwrap().len(), 1, "{json}");

    let (_, json) = repo.ec_json(&["repos", "prune"]);
    assert_eq!(json["pruned"], serde_json::json!([]), "a second prune finds nothing: {json}");
}

#[test]
fn heatmap_has_streaks_and_the_page_lists_each_days_commits() {
    let repo = Repo::new();
    assert_eq!(repo.commit_at("a.txt", DATE).0, 0);
    let (_, json) = repo.ec_json(&["heatmap", "--from", "2026-11-20", "--to", "2026-11-25"]);
    assert!(json["streaks"]["longest"].is_u64(), "{json}");

    let page = repo.dir.parent().unwrap().join("map.html");
    let output = repo.ec(&["heatmap", "--from", "2026-11-20", "--to", "2026-11-25", "-o", page.to_str().unwrap()]);
    assert!(output.status.success());
    let html = fs::read_to_string(page).unwrap();
    assert!(html.contains(r#"<script type="application/json" id="ec-commits">{"2026-11-23":[{"repo":"repo""#), "{html}");
    assert!(html.contains("Streak"));
}

#[test]
fn peer_snapshot_exports_registered_history_without_remote_credentials_or_local_paths() {
    let repo = Repo::new().with_remote();
    assert_eq!(repo.commit_at("new.txt", DATE).0, 0);
    repo.git(&["remote", "set-url", "origin", "https://user:secret@example.com/owner/repo.git"]);
    assert_eq!(repo.ec_json(&["repos", "add"]).0, 0);
    let (code, snapshot) = repo.ec_json(&["peer", "snapshot"]);
    assert_eq!(code, 0, "{snapshot}");
    assert_eq!(snapshot["version"], 1);
    assert_eq!(snapshot["skippedRepos"], 0);
    let exported = &snapshot["repos"][0];
    assert_eq!(exported["otherHost"], "example.com");
    assert_eq!(exported["commits"].as_array().unwrap().len(), 2);
    assert_eq!(exported["branches"][repo.head()], serde_json::json!(["main"]));
    let json = snapshot.to_string();
    assert!(!json.contains("secret") && !json.contains(&repo.dir.to_string_lossy().to_string()));
}

#[cfg(unix)]
#[test]
fn peer_reports_merge_live_and_cached_inventories_without_counting_shared_shas_twice() {
    use std::os::unix::fs::PermissionsExt;

    let repo = Repo::new().with_remote();
    assert_eq!(repo.commit_at("new.txt", DATE).0, 0);
    let sha = repo.head();
    repo.git(&["remote", "set-url", "origin", "git@github.com:Example/Project.git"]);
    fs::create_dir_all(repo.home.join("cache/github")).unwrap();
    fs::write(repo.home.join("config.toml"), "[peers.windows]\nhost = \"test-windows\"\n").unwrap();
    let checked = chrono::Utc::now().timestamp();
    fs::write(repo.home.join("cache/github/repos.json"), serde_json::json!({
        "version": 1, "repos": {"example/project": {"found": true, "checked": checked}}
    }).to_string()).unwrap();

    let bin = repo.dir.parent().unwrap().join("bin");
    fs::create_dir(&bin).unwrap();
    let ssh = bin.join("ssh");
    let input = bin.join("inventory.json");
    fs::write(&ssh, "#!/bin/sh\nfor arg; do last=$arg; done\n[ \"$last\" = 'ec peer snapshot --json' ] || exit 99\ncat \"$TEST_INVENTORY\"\n").unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o700)).unwrap();
    let set_inventory = |pushed: bool| {
        let other_sha = "a".repeat(40);
        fs::write(&input, serde_json::json!({
            "version": 1, "skippedRepos": 0,
            "repos": [{
                "id":"0123456789abcdef", "name":"Project", "github":"example/project",
                "hasRemote":true, "defaultBranch":"main",
                "branches":{(sha.clone()): ["main"], (other_sha.clone()): ["topic"]},
                "commits":[
                    {"sha":sha,"date":DATE,"subject":"Shared", "pushed":pushed,"countsAfterPush":!pushed},
                    {"sha":other_sha,"date":DATE,"subject":"Windows only","pushed":false,"countsAfterPush":false}
                ]
            }]
        }).to_string()).unwrap();
    };
    let run = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ec"));
        repo.isolate(&mut command);
        let path = std::env::join_paths(std::iter::once(bin.clone())
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap()))).unwrap();
        let output = command.env("PATH", path).env("TEST_INVENTORY", &input)
            .env_remove("EASIERCOMMIT_OFFLINE").arg("--json").args(args).output().unwrap();
        let json: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
            panic!("{args:?}: {e} {}", String::from_utf8_lossy(&output.stderr))
        });
        (output.status.code().unwrap(), json)
    };

    set_inventory(false);
    let (code, live) = run(&["unpushed", "--require-live"]);
    assert_eq!(code, 0, "{live}");
    assert_eq!(live["peers"][0]["state"], "live");
    assert_eq!(live["total"], 2);
    assert_eq!(live["counted"], 1);
    let short = &sha[..7];
    let shared = live["repos"][0]["commits"].as_array().unwrap().iter()
        .find(|c| c["sha"] == short).unwrap();
    assert_eq!(shared["placements"].as_array().unwrap().len(), 2);

    fs::write(&input, "{ malformed").unwrap();
    let (code, cached) = run(&["unpushed"]);
    assert_eq!(code, 0, "{cached}");
    assert_eq!(cached["peers"][0]["state"], "cached");
    assert!(cached["peers"][0]["ageSeconds"].is_number());
    assert_eq!(cached["total"], 2);
    assert_eq!(run(&["unpushed", "--require-live"]).0, 1);
    let (_, day) = run(&["day", "2026-11-23", "--offline"]);
    let (_, heatmap) = run(&["heatmap", "--from", "2026-11-23", "--to", "2026-11-23", "--offline"]);
    assert_eq!(day["unpushed"], 1);
    assert_eq!(day["afterPush"], heatmap["days"][0]["afterPush"]);
    assert_eq!(day["peers"][0]["state"], "cached");
    assert_eq!(day["cachedUnverified"], 1, "offline cannot verify the cached SHA");
    assert_eq!(day["afterPush"], 0);
    assert!(day.get("remaining").is_none());
    assert!(!day["overLimit"].as_bool().unwrap());

    let github = bin.join("gh");
    fs::write(&github, r#"#!/bin/sh
case "$1:$2" in
    config:get) printf 'example\n';;
    api:graphql)
        directory=$(dirname "$0")
        case "$4" in
            *contributionCalendar*) cat "$directory/github-calendar.json";;
            *'compare(headRef:'*) cat "$directory/github-compare.json";;
            *'object(oid:'*) cat "$directory/github-objects.json";;
            *) exit 98;;
        esac;;
    *) exit 99;;
esac
"#).unwrap();
    fs::set_permissions(&github, fs::Permissions::from_mode(0o700)).unwrap();
    let set_calendar = |count| {
        fs::write(bin.join("github-calendar.json"), serde_json::json!({"data":{"viewer":{
            "login":"example","contributionsCollection":{"contributionCalendar":{"weeks":[{
                "contributionDays":[{"date":"2026-11-23","contributionCount":count}]
            }]}}
        }}}).to_string()).unwrap();
    };
    let target = serde_json::json!({"name":"main", "target":{"oid":"b".repeat(40)}});
    let set_objects = |object: Value| {
        fs::write(bin.join("github-objects.json"), serde_json::json!({"data":{"r0":{
            "defaultBranchRef":target, "object":object
        }}}).to_string()).unwrap();
    };
    set_objects(serde_json::json!({"oid":sha,"__typename":"Commit"}));
    let mut branch = target.clone();
    branch["compare"] = serde_json::json!({"status":"BEHIND","headTarget":{"oid":sha}});
    fs::write(bin.join("github-compare.json"),
        serde_json::json!({"data":{"r0":{"defaultBranchRef":branch}}}).to_string()).unwrap();

    // Windows is offline. GitHub has the commit, but may not have applied it to the calendar yet.
    set_calendar(24);
    let (code, pending) = run(&["day", "2026-11-23", "--refresh"]);
    assert_eq!(code, 0, "{pending}");
    assert_eq!(pending["source"], "github");
    assert_eq!(pending["base"], 24);
    assert_eq!(pending["afterPush"], 24);
    assert_eq!(pending["cachedPushed"], 1);
    assert_eq!(pending["commits"].as_array().unwrap().iter().filter(|c| c["cachedStatus"] == "pushed").count(), 1);

    // Once GitHub counts it, the stale Windows snapshot must not take the result from 25 to 26.
    set_calendar(25);
    let (code, received) = run(&["heatmap", "--from", "2026-11-23", "--to", "2026-11-23", "--refresh"]);
    assert_eq!(code, 0, "{received}");
    assert_eq!(received["days"][0]["base"], 25);
    assert_eq!(received["days"][0]["afterPush"], 25);
    assert_eq!(received["days"][0]["cachedPushed"], 1);
    assert_eq!(received["overLimitDays"], serde_json::json!([]));

    set_calendar(24);
    set_objects(Value::Null);
    let (_, absent) = run(&["day", "2026-11-23", "--refresh"]);
    assert_eq!(absent["afterPush"], 25, "a verified absent SHA stays in the projection");
    assert!(absent.get("cachedUnverified").is_none());

    set_calendar(26);
    fs::write(bin.join("github-objects.json"), r#"{"data":{"r0":null}}"#).unwrap();
    let (_, unknown) = run(&["day", "2026-11-23", "--refresh"]);
    assert_eq!(unknown["cachedUnverified"], 1, "a hidden repository is not proof the SHA is absent");
    assert_eq!(unknown["afterPush"], 26);
    assert!(unknown.get("remaining").is_none());
    assert_eq!(unknown["overLimit"], false);

    let (_, local) = run(&["unpushed", "--local", "--offline"]);
    assert_eq!(local["total"], 1);
    assert!(local.get("peers").is_none());

    set_inventory(true);
    let (code, pushed) = run(&["unpushed", "--require-live"]);
    assert_eq!(code, 0, "{pushed}");
    assert_eq!(pushed["total"], 1, "a remote-tracking ref on Windows supersedes the Mac's unpushed status");
    assert_eq!(pushed["counted"], 0);
    let (_, day) = run(&["day", "2026-11-23", "--offline"]);
    assert_eq!(day["base"], 1);
    assert_eq!(day["afterPush"], 1);
}
