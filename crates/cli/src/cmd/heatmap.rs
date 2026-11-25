use std::io::IsTerminal;
use std::path::PathBuf;

use chrono::{Days, Local, NaiveDate};
use easiercommit_core::error::AppError;
use std::collections::BTreeMap;

use easiercommit_core::activity::RepoActivity;
use easiercommit_core::heatmap::{CachedCommit, CachedCommits, Heatmap};
use serde::Serialize;

use crate::gather::{gather, Scope};
use crate::output::{deliver, to_json, to_toml, warn, Format};
use crate::render;
use crate::render::html::DayCommit;
use crate::peers::{self, Placements, Status};
use crate::Globals;

/// Longest window one heatmap draws; a few years still reads, more does not.
const MAX_DAYS: i64 = 3 * 366;

#[derive(clap::Args)]
pub struct Args {
    /// Centre of the window, YYYY-MM-DD. Defaults to today.
    #[arg(long, value_name = "DATE", conflicts_with_all = ["from", "year"])]
    around: Option<NaiveDate>,

    /// Days shown on each side of --around.
    #[arg(long, default_value_t = 30, value_name = "N", conflicts_with_all = ["from", "year"])]
    days: u64,

    /// First day of an explicit window. Needs --to.
    #[arg(long, value_name = "DATE", requires = "to", conflicts_with = "year")]
    from: Option<NaiveDate>,

    /// Last day of an explicit window. Needs --from.
    #[arg(long, value_name = "DATE", requires = "from")]
    to: Option<NaiveDate>,

    /// A whole calendar year.
    #[arg(long, value_name = "YEAR")]
    year: Option<i32>,

    /// text (terminal grid), json, toml, svg or html (a self-contained page).
    #[arg(short, long, value_enum)]
    format: Option<Format>,

    /// Write to this file instead of stdout; its extension picks the format.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Ask GitHub again for every day in the window, ignoring cached counts.
    #[arg(long)]
    refresh: bool,

    /// Only the repository `-C` names (the current one by default), from its own git history: pushed commits
    /// now, plus what a push adds. GitHub is not asked, and the daily limit, which covers every repo, is off.
    #[arg(long)]
    only_repo: bool,

    #[command(flatten)]
    pub at: crate::RepoArg,

    #[command(flatten)]
    network: crate::Network,

    #[command(flatten)]
    peer: peers::PeerArgs,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'a> {
    #[serde(flatten)]
    heatmap: &'a Heatmap,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    warnings: &'a Vec<String>,
    #[serde(skip_serializing_if = "<[Status]>::is_empty")]
    peers: &'a [Status],
}

/// Every commit in the window, by day, for the page's day panel.
fn day_commits(repos: &[RepoActivity], map: &Heatmap, placements: &Placements, cached: &CachedCommits) -> BTreeMap<String, Vec<DayCommit>> {
    let mut days: BTreeMap<String, Vec<DayCommit>> = BTreeMap::new();
    for repo in repos {
        let cached = cached.get(&repo.repo);
        for c in &repo.commits {
            let day = c.day();
            if day < map.from.as_str() || day > map.to.as_str() {
                continue;
            }
            let sources = peers::label(peers::locations(placements, &repo.repo, &c.sha));
            days.entry(day.to_string()).or_default().push(DayCommit {
                repo: if sources.is_empty() { repo.name.clone() } else { format!("{} [{sources}]", repo.name) },
                sha: c.sha.chars().take(7).collect(),
                time: c.date.get(11..16).unwrap_or("").to_string(),
                subject: c.subject.clone(),
                state: match (cached.and_then(|states| states.get(&c.sha)), c.pushed, c.counts_after_push) {
                    (Some(CachedCommit::Pushed), _, _) => "on GitHub, contribution status unknown",
                    (Some(CachedCommit::Unverified), _, _) => "cached, unverified",
                    (_, true, _) => "pushed",
                    (_, false, true) => "unpushed, will count",
                    (_, false, false) => "unpushed, won't count",
                },
            });
        }
    }
    for list in days.values_mut() {
        list.sort_by(|a, b| a.time.cmp(&b.time));
    }
    days
}

fn window(args: &Args) -> Result<(NaiveDate, NaiveDate), AppError> {
    let invalid = |m: String| AppError::Invalid(m);
    let (from, to) = if let Some(year) = args.year {
        let start = NaiveDate::from_ymd_opt(year, 1, 1).ok_or_else(|| invalid(format!("no such year: {year}")))?;
        let end = NaiveDate::from_ymd_opt(year, 12, 31).ok_or_else(|| invalid(format!("no such year: {year}")))?;
        (start, end)
    } else if let (Some(from), Some(to)) = (args.from, args.to) {
        (from, to)
    } else {
        let centre = args.around.unwrap_or_else(|| Local::now().date_naive());
        let span = Days::new(args.days);
        let from = centre.checked_sub_days(span).ok_or_else(|| invalid("window starts before year 1".into()))?;
        let to = centre.checked_add_days(span).ok_or_else(|| invalid("window ends too far ahead".into()))?;
        (from, to)
    };
    if to < from {
        return Err(invalid(format!("window ends before it starts: {from} to {to}")));
    }
    if (to - from).num_days() >= MAX_DAYS {
        return Err(invalid(format!("window is longer than {MAX_DAYS} days; draw one year at a time with --year")));
    }
    Ok((from, to))
}

pub fn run(globals: &Globals, args: Args) -> Result<(), AppError> {
    let (from, to) = window(&args)?;
    let scope = if args.only_repo { Scope::CurrentRepo } else { Scope::Everything };
    let mut gathered = gather(&globals.repo, scope, args.network.offline, args.refresh, from, to, args.peer.mode(args.network.offline))?;
    warn(&gathered.warnings);
    if args.only_repo {
        gathered.config.max_per_day = 0;
        gathered.config.warn_per_day = 0;
    }
    let mut map = gathered.heatmap(from, to);
    if args.only_repo {
        map.repo = gathered.repos.first().map(|r| r.name.clone());
    }
    let file = args.output.as_deref();
    let format = Format::pick(args.format, file, globals.json);
    let report = Report { heatmap: &map, warnings: &gathered.warnings, peers: &gathered.peers };
    let sources = peers::summary(&gathered.peers);

    let text = match format {
        Format::Json => to_json(&report),
        Format::Toml => to_toml(&report)?,
        Format::Svg => render::svg::heatmap_with_sources(&map, &sources),
        Format::Html => render::html::heatmap(&map, &gathered.warnings, &day_commits(&gathered.repos, &map, &gathered.placements, &gathered.cached_commits), &sources),
        Format::Text => {
            let color = file.is_none() && std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
            sources + &render::text::heatmap(&map, color)
        }
    };
    deliver(&text, file)?;

    // Data on stdout is usually read by an agent: tell it how to show a person the picture.
    if file.is_none() && matches!(format, Format::Json | Format::Toml) {
        eprintln!(
            "ec: hint: to show this to a person, run `ec heatmap --from {from} --to {to} --format html -o heatmap.html` \
             and open the file in an HTML viewer (in T3 Code: html_render), or use --format svg for an image"
        );
    }
    Ok(())
}
