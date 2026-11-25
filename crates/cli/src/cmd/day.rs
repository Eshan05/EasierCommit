use std::fmt::Write;
use std::path::PathBuf;

use chrono::{Local, NaiveDate};
use easiercommit_core::error::AppError;
use serde::Serialize;

use crate::gather::{gather, Scope};
use crate::output::{deliver, to_json, to_toml, warn, Format};
use crate::Globals;

#[derive(clap::Args)]
pub struct Args {
    /// The day, YYYY-MM-DD. Defaults to today.
    #[arg(value_name = "DATE")]
    date: Option<NaiveDate>,

    /// text, json or toml. For a picture, use `ec heatmap`.
    #[arg(short, long, value_enum)]
    format: Option<DayFormat>,

    /// Write to this file instead of stdout; its extension picks the format.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Ask GitHub again even if its count for the day is cached.
    #[arg(long)]
    refresh: bool,

    #[command(flatten)]
    pub at: crate::RepoArg,

    #[command(flatten)]
    network: crate::Network,
}

/// One day is a list, not a picture, so only the data formats.
#[derive(Clone, Copy, clap::ValueEnum)]
enum DayFormat {
    Text,
    Json,
    Toml,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DayCommit {
    repo: String,
    path: String,
    sha: String,
    date: String,
    subject: String,
    pushed: bool,
    counts_after_push: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    date: String,
    source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    github: Option<i64>,
    base: i64,
    unpushed: u32,
    unpushed_counted: u32,
    after_push: i64,
    max_per_day: u32,
    /// 0 when the warning is off.
    warn_per_day: u32,
    /// Commits that still fit under the limit; absent when the limit is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    remaining: Option<i64>,
    over_limit: bool,
    over_warning: bool,
    commits: Vec<DayCommit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    warnings: Vec<String>,
}

pub fn run(globals: &Globals, args: Args) -> Result<(), AppError> {
    let date = args.date.unwrap_or_else(|| Local::now().date_naive());
    let gathered = gather(&globals.repo, Scope::Everything, args.network.offline, args.refresh, date, date)?;
    warn(&gathered.warnings);
    let map = gathered.heatmap(date, date);
    let day = &map.days[0];
    let key = date.to_string();

    let mut commits: Vec<DayCommit> = gathered
        .repos
        .iter()
        .flat_map(|repo| {
            repo.commits.iter().filter(|c| c.day() == key).map(|c| DayCommit {
                repo: repo.name.clone(),
                path: repo.repo.clone(),
                sha: c.sha.chars().take(7).collect(),
                date: c.date.clone(),
                subject: c.subject.clone(),
                pushed: c.pushed,
                counts_after_push: c.counts_after_push,
            })
        })
        .collect();
    commits.sort_by(|a, b| a.date.cmp(&b.date));

    let max = gathered.config.max_per_day;
    let report = Report {
        date: key,
        source: map.source,
        github: day.github,
        base: day.base,
        unpushed: day.unpushed,
        unpushed_counted: day.unpushed_counted,
        after_push: day.after_push,
        max_per_day: max,
        warn_per_day: gathered.warn_per_day(),
        remaining: (max > 0).then(|| (i64::from(max) - day.after_push).max(0)),
        over_limit: day.over_limit,
        over_warning: day.over_warning,
        commits,
        warnings: gathered.warnings,
    };

    let format = match args.format {
        Some(format) => format,
        None => match Format::pick(None, args.output.as_deref(), globals.json) {
            Format::Json => DayFormat::Json,
            Format::Toml => DayFormat::Toml,
            Format::Text => DayFormat::Text,
            Format::Svg | Format::Html => {
                return Err(AppError::Invalid(
                    "ec day writes text, json or toml; for a picture use `ec heatmap --around <DATE>`".into(),
                ))
            }
        },
    };
    let text = match format {
        DayFormat::Json => to_json(&report),
        DayFormat::Toml => to_toml(&report)?,
        DayFormat::Text => render(&report),
    };
    deliver(&text, args.output.as_deref())
}

fn render(report: &Report) -> String {
    use crate::style::{pad, paint, BAD, BOLD, DIM, GOOD, NAME, SHA, WARN};
    let mut text = String::new();
    let weekday = report.date.parse::<NaiveDate>().map(|d| d.format(" (%A)").to_string()).unwrap_or_default();
    let base = match report.source {
        "github" => format!("GitHub {}", report.base),
        _ => format!("pushed {} (local only)", report.base),
    };
    let mut limit = match report.remaining {
        Some(_) if report.over_limit => paint(BAD, format!(" — over the limit of {}", report.max_per_day)),
        Some(left) if report.over_warning => format!(" of {} ({} left)", report.max_per_day, paint(WARN, left)),
        Some(left) => format!(" of {} ({} left)", report.max_per_day, paint(GOOD, left)),
        None => String::new(),
    };
    if report.over_warning {
        limit += &paint(WARN, format!(" — past the warning of {}", report.warn_per_day));
    } else if report.warn_per_day > 0 && !report.over_limit {
        limit += &paint(DIM, format!(" · warning at {}", report.warn_per_day));
    }
    let _ = writeln!(text, "{}{weekday}", paint(BOLD, &report.date));
    let _ = writeln!(
        text,
        "{base} · unpushed {} ({} will count) · after push {}{limit}",
        paint(if report.unpushed > 0 { WARN } else { DIM }, report.unpushed),
        report.unpushed_counted,
        paint(BOLD, report.after_push)
    );
    if report.commits.is_empty() {
        text.push_str("No local commits by you on this day.\n");
        return text;
    }
    let width = report.commits.iter().map(|c| c.repo.len()).max().unwrap_or(0);
    for c in &report.commits {
        let time = c.date.get(11..16).unwrap_or("");
        let state = match (c.pushed, c.counts_after_push) {
            (true, _) => paint(GOOD, "pushed  "),
            (false, true) => paint(WARN, "unpushed"),
            (false, false) => paint(DIM, "local   "),
        };
        let _ = writeln!(
            text,
            "  {}  {}  {}  {state}  {}",
            paint(DIM, time),
            pad(NAME, &c.repo, width),
            paint(SHA, &c.sha),
            c.subject
        );
    }
    text
}
