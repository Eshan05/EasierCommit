//! A heatmap window: GitHub's counts per day, plus your unpushed commits and what each day becomes after a push.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use serde::Serialize;

use crate::activity::RepoActivity;

/// This report's verification of commits previously seen in a cached peer snapshot.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CachedCommit {
    Pushed,
    Unverified,
}

pub type CachedCommits = BTreeMap<String, BTreeMap<String, CachedCommit>>;

pub fn is_zero(value: &u32) -> bool {
    *value == 0
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeatDay {
    pub date: String,
    /// 0 = Sunday … 6 = Saturday, as on GitHub.
    pub weekday: u8,
    /// What GitHub shows now. Absent when GitHub was not asked; `base` then counts your pushed local commits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github: Option<i64>,
    /// The count everything else adds to: `github` when known, otherwise your pushed local commits.
    pub base: i64,
    /// Your unpushed commits dated this day, in every repo.
    pub unpushed: u32,
    /// The unpushed commits GitHub should count once pushed (default branch, repo has a remote).
    pub unpushed_counted: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub cached_pushed: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub cached_unverified: u32,
    pub after_push: i64,
    /// 0–4 like GitHub's colours, from quartiles of this window's non-zero `base` counts.
    pub level: u8,
    pub level_after_push: u8,
    /// `after_push` is above the daily limit.
    pub over_limit: bool,
    /// `after_push` is above the warning threshold but not over the limit.
    pub over_warning: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub base: i64,
    pub unpushed: u32,
    pub unpushed_counted: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub cached_pushed: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub cached_unverified: u32,
    pub after_push: i64,
}

/// Runs of consecutive days with at least one contribution, within the window and up to today.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Streaks {
    /// The run ending today, or yesterday when today has nothing yet (today can still be filled).
    pub current: u32,
    pub longest: u32,
    pub current_after_push: u32,
    pub longest_after_push: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heatmap {
    pub from: String,
    pub to: String,
    /// 0 when the limit is off.
    pub max_per_day: u32,
    /// 0 when the warning is off.
    pub warn_per_day: u32,
    /// "github" when `base` is GitHub's count, "local" when it counts pushed local commits only.
    pub source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github_login: Option<String>,
    /// The one repository counted, from its git history; absent for the view across all your repositories.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// Upper bounds of levels 1–3; anything above the last is level 4.
    pub thresholds: [i64; 3],
    pub totals: Totals,
    pub streaks: Streaks,
    pub over_limit_days: Vec<String>,
    pub over_warning_days: Vec<String>,
    pub days: Vec<HeatDay>,
}

pub struct GithubCounts<'a> {
    pub login: &'a str,
    pub days: &'a BTreeMap<String, i64>,
}

pub fn build(
    from: NaiveDate,
    to: NaiveDate,
    today: NaiveDate,
    github: Option<GithubCounts>,
    repos: &[RepoActivity],
    cached: &CachedCommits,
    max_per_day: u32,
    warn_per_day: u32,
) -> Heatmap {
    let mut unpushed: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    let mut pushed_local: BTreeMap<&str, i64> = BTreeMap::new();
    let mut cached_by_day: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    for repo in repos {
        let cached = cached.get(&repo.repo);
        for commit in &repo.commits {
            let day = commit.day();
            match cached.and_then(|states| states.get(&commit.sha)) {
                Some(CachedCommit::Pushed) => {
                    cached_by_day.entry(day).or_default().0 += 1;
                    *pushed_local.entry(day).or_default() += 1;
                }
                Some(CachedCommit::Unverified) => cached_by_day.entry(day).or_default().1 += 1,
                None if commit.pushed => *pushed_local.entry(day).or_default() += 1,
                None => {
                    let entry = unpushed.entry(day).or_default();
                    entry.0 += 1;
                    entry.1 += u32::from(commit.counts_after_push);
                }
            }
        }
    }

    let mut days: Vec<HeatDay> = from
        .iter_days()
        .take_while(|d| *d <= to)
        .map(|date| {
            let key = date.to_string();
            let github_count = github.as_ref().map(|g| g.days.get(&key).copied().unwrap_or(0));
            let base = github_count.unwrap_or_else(|| pushed_local.get(key.as_str()).copied().unwrap_or(0));
            let (all, counted) = unpushed.get(key.as_str()).copied().unwrap_or_default();
            let (cached_pushed, cached_unverified) = cached_by_day.get(key.as_str()).copied().unwrap_or_default();
            let after_push = base + i64::from(counted);
            HeatDay {
                weekday: date.weekday().num_days_from_sunday() as u8,
                github: github_count,
                base,
                unpushed: all,
                unpushed_counted: counted,
                cached_pushed,
                cached_unverified,
                after_push,
                level: 0,
                level_after_push: 0,
                over_limit: cached_unverified == 0 && max_per_day > 0 && after_push > i64::from(max_per_day),
                over_warning: cached_unverified == 0 && warn_per_day > 0
                    && after_push > i64::from(warn_per_day)
                    && !(max_per_day > 0 && after_push > i64::from(max_per_day)),
                date: key,
            }
        })
        .collect();

    let thresholds = quartiles(days.iter().map(|d| d.base));
    for day in &mut days {
        day.level = level(day.base, thresholds);
        day.level_after_push = level(day.after_push, thresholds);
    }
    let totals = Totals {
        base: days.iter().map(|d| d.base).sum(),
        unpushed: days.iter().map(|d| d.unpushed).sum(),
        unpushed_counted: days.iter().map(|d| d.unpushed_counted).sum(),
        cached_pushed: days.iter().map(|d| d.cached_pushed).sum(),
        cached_unverified: days.iter().map(|d| d.cached_unverified).sum(),
        after_push: days.iter().map(|d| d.after_push).sum(),
    };
    Heatmap {
        from: from.to_string(),
        to: to.to_string(),
        max_per_day,
        warn_per_day,
        source: if github.is_some() { "github" } else { "local" },
        github_login: github.map(|g| g.login.to_string()).filter(|l| !l.is_empty()),
        repo: None,
        thresholds,
        totals,
        streaks: Streaks {
            current: current_streak(&days, today, |d| d.base),
            longest: longest_streak(&days, today, |d| d.base),
            current_after_push: current_streak(&days, today, |d| d.after_push),
            longest_after_push: longest_streak(&days, today, |d| d.after_push),
        },
        over_limit_days: days.iter().filter(|d| d.over_limit).map(|d| d.date.clone()).collect(),
        over_warning_days: days.iter().filter(|d| d.over_warning).map(|d| d.date.clone()).collect(),
        days,
    }
}

fn up_to_today(days: &[HeatDay], today: NaiveDate) -> std::slice::Iter<'_, HeatDay> {
    let today = today.to_string();
    days[..days.partition_point(|d| d.date <= today)].iter()
}

fn current_streak(days: &[HeatDay], today: NaiveDate, count: impl Fn(&HeatDay) -> i64) -> u32 {
    let mut past = up_to_today(days, today).rev().peekable();
    // An empty today does not break the streak yet.
    if past.peek().is_some_and(|d| d.date == today.to_string() && count(d) == 0) {
        past.next();
    }
    past.take_while(|d| count(d) > 0).count() as u32
}

fn longest_streak(days: &[HeatDay], today: NaiveDate, count: impl Fn(&HeatDay) -> i64) -> u32 {
    let (mut best, mut run) = (0, 0);
    for day in up_to_today(days, today) {
        run = if count(day) > 0 { run + 1 } else { 0 };
        best = best.max(run);
    }
    best
}

/// Nearest-rank quartiles of the non-zero counts, which is how GitHub picks its colours.
pub fn quartiles(counts: impl Iterator<Item = i64>) -> [i64; 3] {
    let mut values: Vec<i64> = counts.filter(|c| *c > 0).collect();
    if values.is_empty() {
        return [1, 2, 3];
    }
    values.sort_unstable();
    let rank = |p: f64| values[((p * values.len() as f64).ceil() as usize).clamp(1, values.len()) - 1];
    [rank(0.25), rank(0.5), rank(0.75)]
}

pub fn level(count: i64, [q1, q2, q3]: [i64; 3]) -> u8 {
    match count {
        c if c <= 0 => 0,
        c if c <= q1 => 1,
        c if c <= q2 => 2,
        c if c <= q3 => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_follow_quartiles_of_non_zero_days() {
        let t = quartiles([0, 1, 2, 3, 4, 5, 6, 7, 8].into_iter());
        assert_eq!(t, [2, 4, 6]);
        assert_eq!([0, 1, 2, 3, 4, 5, 6, 7, 8].map(|c| level(c, t)), [0, 1, 1, 2, 2, 3, 3, 4, 4]);
    }

    fn day(date: &str, base: i64, after_push: i64) -> HeatDay {
        HeatDay {
            date: date.into(),
            weekday: 0,
            github: None,
            base,
            unpushed: 0,
            unpushed_counted: 0,
            cached_pushed: 0,
            cached_unverified: 0,
            after_push,
            level: 0,
            level_after_push: 0,
            over_limit: false,
            over_warning: false,
        }
    }

    #[test]
    fn streaks_count_up_to_today_and_forgive_an_empty_today() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        let days = [
            day("2026-11-21", 1, 1),
            day("2026-11-22", 2, 2),
            day("2026-11-23", 0, 1),
            day("2026-11-24", 3, 3),
            day("2026-11-25", 1, 1),
            day("2026-11-26", 0, 2),
            day("2026-11-27", 5, 5),
        ];
        assert_eq!(current_streak(&days, today, |d| d.base), 2, "an empty today keeps yesterday's run");
        assert_eq!(longest_streak(&days, today, |d| d.base), 2);
        assert_eq!(current_streak(&days, today, |d| d.after_push), 6, "a push fills the gap");
        assert_eq!(longest_streak(&days, today, |d| d.after_push), 6, "days after today are not counted");
    }

    #[test]
    fn an_empty_window_still_has_usable_levels() {
        assert_eq!(quartiles([0, 0].into_iter()), [1, 2, 3]);
        assert_eq!(level(5, [1, 2, 3]), 4);
    }
}
