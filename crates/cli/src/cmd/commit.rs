use std::fmt::Write;

use chrono::{DateTime, Days, FixedOffset, Local, NaiveDate, NaiveDateTime, TimeZone};
use easiercommit_core::config::Config;
use easiercommit_core::error::AppError;
use easiercommit_core::git::commit::{backdated_commit, preview_commit, BackdatedCommit, PreviewFile};
use easiercommit_core::git::repo::repo_root;
use serde::Serialize;

use crate::gather::{gather, Scope};
use crate::output::{warn, Output};
use crate::Globals;

/// Days searched on each side for room when a day is full.
const NEARBY_DAYS: u64 = 7;

#[derive(clap::Args)]
pub struct Args {
    /// Files to commit, relative to the repository root (as `ec status` prints them).
    #[arg(required = true, value_name = "FILE")]
    files: Vec<String>,

    /// Commit message.
    #[arg(short, long)]
    message: String,

    /// Author and committer date: RFC 3339 such as 2026-11-23T18:30:00+05:30, or without the offset for local time.
    #[arg(long = "at", value_name = "DATE")]
    date: String,

    /// Author name. Needs --author-email too; otherwise git's configured identity is used.
    #[arg(long, requires = "author_email")]
    author_name: Option<String>,

    /// Author email. Needs --author-name too.
    #[arg(long, requires = "author_name")]
    author_email: Option<String>,

    /// Check the commit, the date and the daily limit, and show what it would include, without changing anything.
    #[arg(long)]
    dry_run: bool,

    /// Commit even if the day would go over the daily limit (`ec config set max-per-day`).
    #[arg(long)]
    over_limit: bool,

    #[command(flatten)]
    pub at: crate::RepoArg,

    #[command(flatten)]
    network: crate::Network,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Limit {
    day: String,
    /// The day's count once this commit and every unpushed one are pushed.
    count: i64,
    max: u32,
    /// "github" or "local" (pushed local commits only, when GitHub was not asked or not reachable).
    source: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'a> {
    dry_run: bool,
    /// Short SHA of the new commit; absent for a dry run.
    commit: Option<String>,
    branch: Option<String>,
    date: &'a str,
    files: &'a [PreviewFile],
    /// Absent when the limit is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<Limit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    warnings: Vec<String>,
}

fn parse_date(text: &str) -> Result<DateTime<FixedOffset>, AppError> {
    let text = text.trim();
    if let Ok(date) = DateTime::parse_from_rfc3339(text) {
        return Ok(date);
    }
    for format in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M"] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(text, format) {
            if let Some(local) = Local.from_local_datetime(&naive).earliest() {
                return Ok(local.fixed_offset());
            }
        }
    }
    Err(AppError::Invalid(format!(
        "cannot read the date {text:?}; use RFC 3339 like 2026-11-23T18:30:00+05:30, or 2026-11-23T18:30 for local time"
    )))
}

pub fn run(globals: &Globals, args: Args, out: &Output) -> Result<(), AppError> {
    let date = parse_date(&args.date)?;
    let request = BackdatedCommit {
        repo: repo_root(&globals.repo)?,
        files: args.files,
        message: args.message,
        date: date.to_rfc3339(),
        author_name: args.author_name,
        author_email: args.author_email,
    };

    // The app quietly skips unchanged files; from the command line that is almost always a wrong path.
    let preview = preview_commit(&request)?;
    if !preview.unchanged.is_empty() {
        return Err(AppError::Invalid(format!("no changes to commit in: {}", preview.unchanged.join(", "))));
    }

    let (limit, warnings) = check_limit(args.network.offline, &request.repo, date.date_naive(), args.over_limit)?;

    let date = request.date.clone();
    let (commit, branch) = if args.dry_run {
        (None, None)
    } else {
        let result = backdated_commit(request)?;
        (Some(result.commit), result.branch)
    };
    let report = Report { dry_run: args.dry_run, commit, branch, date: &date, files: &preview.files, limit, warnings };
    out.emit(&report, || render(&report));
    Ok(())
}

/// Counts the day as GitHub will show it after a push, this commit included, and refuses to go over the limit.
fn check_limit(offline: bool, repo: &str, day: NaiveDate, allow: bool) -> Result<(Option<Limit>, Vec<String>), AppError> {
    // With the limit off there is nothing to count, so no scan and no GitHub request.
    if Config::load()?.max_per_day == 0 {
        return Ok((None, Vec::new()));
    }
    let from = day.checked_sub_days(Days::new(NEARBY_DAYS)).unwrap_or(day);
    let to = day.checked_add_days(Days::new(NEARBY_DAYS)).unwrap_or(day);
    let gathered = gather(repo, Scope::Everything, offline, false, from, to)?;
    warn(&gathered.warnings);
    let max = gathered.config.max_per_day;
    if max == 0 {
        return Ok((None, gathered.warnings));
    }
    let map = gathered.heatmap(from, to);
    let key = day.to_string();
    let Some(today) = map.days.iter().find(|d| d.date == key) else {
        return Ok((None, gathered.warnings));
    };
    let count = today.after_push + 1;
    if count > i64::from(max) && !allow {
        let mut room: Vec<_> = map.days.iter().filter(|d| d.after_push < i64::from(max)).collect();
        room.sort_by_key(|d| (d.date.parse::<NaiveDate>().map_or(i64::MAX, |x| (x - day).num_days().abs()), d.date.clone()));
        let nearby: Vec<String> = room.iter().take(4).map(|d| format!("{} ({} free)", d.date, i64::from(max) - d.after_push)).collect();
        let source = if map.source == "github" { "on GitHub" } else { "pushed" };
        let mut message = format!(
            "{key} would reach {count} contributions, over the limit of {max} per day \
             ({} {source} + {} unpushed + this commit)",
            today.base, today.unpushed_counted
        );
        if !nearby.is_empty() {
            let _ = write!(message, "; days with room: {}", nearby.join(", "));
        }
        message.push_str(". Pass --over-limit to commit anyway.");
        return Err(AppError::Limit(message));
    }
    Ok((Some(Limit { day: key, count, max, source: map.source }), gathered.warnings))
}

fn render(report: &Report) -> String {
    use crate::style::{paint, BAD, BOLD, BRANCH, DIM, GOOD, SHA, WARN};
    let mut text = String::new();
    let count = report.files.len();
    let noun = if count == 1 { "file" } else { "files" };
    match &report.commit {
        Some(sha) => {
            let branch = report.branch.as_deref().map(|b| format!(" on {}", paint(BRANCH, b))).unwrap_or_default();
            let _ = writeln!(text, "{} {}{branch}: {count} {noun}, dated {}", paint(GOOD, "Committed"), paint(SHA, sha), paint(BOLD, report.date));
        }
        None => {
            let _ = writeln!(text, "{} {count} {noun}, dated {}", paint(WARN, "Would commit"), paint(BOLD, report.date));
        }
    }
    for file in report.files {
        let _ = writeln!(text, "  {} {}", paint(DIM, &file.status), file.path);
    }
    if let Some(limit) = &report.limit {
        let over = if limit.count > i64::from(limit.max) { paint(BAD, " (over, allowed by --over-limit)") } else { String::new() };
        let _ = writeln!(text, "{}: {} of {} after push{over}", limit.day, paint(BOLD, limit.count), limit.max);
    }
    text
}
