//! GitHub's contribution count per day, cached per account and per day.
//!
//! Counts come from the `gh` CLI, or the app's device-flow token when gh is not signed in (see `github::session`).
//! Each account has its own cache file, named after the account the counts are for, so
//! `gh auth switch` never shows another account's counts. If GitHub answers for a different login than expected,
//! that login's cache is used and the whole window is fetched for it.
//!
//! Days before yesterday are kept until something invalidates them: a change in which commits dated that day are
//! pushed, or `refresh`. Yesterday and later are re-fetched after a few minutes. Missing or stale days are fetched in
//! as few range queries as possible, at most a year each, which is GitHub's limit for one query.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Days, Local, NaiveDate};
use serde::{Deserialize, Serialize};

use super::{session, Session};
use crate::config::write_atomic;
use crate::error::AppError;

const CACHE_VERSION: u32 = 1;
/// How long counts for yesterday and later stay fresh.
const RECENT_TTL_SECS: u64 = 10 * 60;
const MAX_QUERY_DAYS: u64 = 365;
const FILE_PREFIX: &str = "contributions-";

#[derive(Debug, Default, Serialize, Deserialize)]
struct Cache {
    version: u32,
    login: String,
    /// date → (count, fetched at, unix seconds)
    days: BTreeMap<String, (i64, u64)>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayCounts {
    pub login: String,
    /// date → contributions GitHub shows for that day.
    pub days: BTreeMap<String, i64>,
    /// How many of the requested days came from the cache.
    pub cached_days: usize,
    pub fetched_days: usize,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn github_dir(cache_dir: &Path) -> PathBuf {
    cache_dir.join("github")
}

fn cache_file(cache_dir: &Path, login: &str) -> PathBuf {
    // Logins are letters, digits and hyphens; anything else is dropped so a login can never escape the folder.
    let name: String = login.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    github_dir(cache_dir).join(format!("{FILE_PREFIX}{name}.json"))
}

fn read(path: &Path) -> Option<Cache> {
    fs::read(path).ok().and_then(|bytes| serde_json::from_slice::<Cache>(&bytes).ok()).filter(|c| c.version == CACHE_VERSION)
}

fn load(cache_dir: &Path, login: &str) -> Cache {
    read(&cache_file(cache_dir, login))
        .filter(|c| c.login.eq_ignore_ascii_case(login))
        .unwrap_or_else(|| Cache { version: CACHE_VERSION, login: login.to_string(), days: BTreeMap::new() })
}

fn save(path: &Path, cache: &Cache) {
    if let Ok(bytes) = serde_json::to_vec(cache) {
        // A cache that cannot be written only costs a re-fetch.
        let _ = write_atomic(path, &bytes);
    }
}

/// Forget cached counts for these days in every account's cache, e.g. after commits dated on them were pushed.
pub fn invalidate_days(cache_dir: &Path, days: &[String]) {
    if days.is_empty() {
        return;
    }
    let Ok(entries) = fs::read_dir(github_dir(cache_dir)) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_cache = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(FILE_PREFIX) && n.ends_with(".json"));
        let Some(mut cache) = read(&path).filter(|_| is_cache) else { continue };
        let before = cache.days.len();
        for day in days {
            cache.days.remove(day);
        }
        if cache.days.len() != before {
            save(&path, &cache);
        }
    }
}

fn dates(from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
    from.iter_days().take_while(|d| *d <= to).collect()
}

/// Counts for every day in `from..=to`, from the signed-in account's cache where it is fresh and from GitHub
/// otherwise.
pub fn day_counts(from: NaiveDate, to: NaiveDate, refresh: bool, cache_dir: &Path) -> Result<DayCounts, AppError> {
    if to < from {
        return Err(AppError::Invalid(format!("range ends before it starts: {from} to {to}")));
    }
    let session = session()?;
    let mut cache = load(cache_dir, &session.login);
    let now = now_secs();
    let recent = Local::now().date_naive().checked_sub_days(Days::new(1)).unwrap_or(from);
    let fresh = |date: &NaiveDate, fetched: u64| *date < recent || now.saturating_sub(fetched) < RECENT_TTL_SECS;
    let wanted = dates(from, to);
    let stale: Vec<NaiveDate> = wanted
        .iter()
        .filter(|d| refresh || !matches!(cache.days.get(&d.to_string()), Some((_, at)) if fresh(d, *at)))
        .copied()
        .collect();
    let mut fetched_days = stale.len();

    if !stale.is_empty() {
        let mut fetched_now: BTreeMap<String, i64> = BTreeMap::new();
        let (mut start, mut end) = (stale[0], *stale.last().unwrap());
        while start <= end {
            let chunk_end = start.checked_add_days(Days::new(MAX_QUERY_DAYS - 1)).unwrap_or(end).min(end);
            let (login, fetched) = fetch_range(&session, start, chunk_end)?;
            if !cache.login.eq_ignore_ascii_case(&login) {
                // GitHub answered for another account than expected (e.g. gh's config and token disagree):
                // use that account's cache, and fetch the whole window for it.
                cache = load(cache_dir, &login);
                if !fetched_now.is_empty() || start != from || end != to {
                    fetched_now.clear();
                    (start, end) = (from, to);
                    fetched_days = wanted.len();
                    continue;
                }
            }
            fetched_now.extend(fetched);
            start = chunk_end.checked_add_days(Days::new(1)).unwrap_or(end);
            if chunk_end == end {
                break;
            }
        }
        for (date, count) in &fetched_now {
            cache.days.insert(date.clone(), (*count, now));
        }
        // Another `ec` may have invalidated days while this one was fetching. Write only the days fetched here
        // onto what is on disk now, so those invalidations are not undone.
        let mut latest = load(cache_dir, &cache.login);
        for (date, count) in fetched_now {
            latest.days.insert(date, (count, now));
        }
        save(&cache_file(cache_dir, &cache.login), &latest);
    }

    let days = wanted
        .iter()
        .map(|d| {
            let key = d.to_string();
            let count = cache.days.get(&key).map_or(0, |(count, _)| *count);
            (key, count)
        })
        .collect();
    Ok(DayCounts { login: cache.login, days, cached_days: wanted.len() - fetched_days, fetched_days })
}

fn fetch_range(session: &Session, from: NaiveDate, to: NaiveDate) -> Result<(String, Vec<(String, i64)>), AppError> {
    let query = format!(
        "{{ viewer {{ login contributionsCollection(from: \"{from}T00:00:00Z\", to: \"{to}T23:59:59Z\") \
         {{ contributionCalendar {{ weeks {{ contributionDays {{ date contributionCount }} }} }} }} }} }}"
    );
    let body = session.graphql(&query)?;
    let viewer = &body["data"]["viewer"];
    let login = viewer["login"].as_str().unwrap_or_default().to_string();
    let weeks = viewer["contributionsCollection"]["contributionCalendar"]["weeks"]
        .as_array()
        .ok_or_else(|| AppError::Http("no contribution data returned".into()))?;
    let (from_s, to_s) = (from.to_string(), to.to_string());
    let days = weeks
        .iter()
        .filter_map(|w| w["contributionDays"].as_array())
        .flatten()
        .filter_map(|d| Some((d["date"].as_str()?.to_string(), d["contributionCount"].as_i64()?)))
        .filter(|(date, _)| *date >= from_s && *date <= to_s)
        .collect();
    Ok((login, days))
}
