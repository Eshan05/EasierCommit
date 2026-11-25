//! GitHub API access with two interchangeable backends:
//!   1. the `gh` CLI (primary — no token handling), and
//!   2. a device-flow token from the keychain (fallback for machines w/o gh).
//! Both speak the same GraphQL, so callers don't care which is in use.

pub mod contributions;
pub mod gh;
pub mod repos;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubUser {
    pub login: String,
    pub name: Option<String>,
    pub avatar_url: String,
    pub verified_emails: Vec<String>,
    /// Year the account was created - earliest selectable year for the heatmap.
    pub created_year: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub signed_in: bool,
    pub user: Option<GithubUser>,
    /// "gh" | "token" | null - which backend authenticated the session.
    pub source: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContributionDay {
    pub date: String,
    pub count: i64,
    /// 0-4, matching GitHub's 5 color buckets (NONE … FOURTH_QUARTILE).
    pub level: u8,
    /// 0 = Sunday … 6 = Saturday.
    pub weekday: u8,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContributionWeek {
    pub days: Vec<ContributionDay>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContributionCalendar {
    pub total_contributions: i64,
    pub weeks: Vec<ContributionWeek>,
}

enum Source {
    Gh,
    Token(String),
}

fn source_label(source: &Source) -> &'static str {
    match source {
        Source::Gh => "gh",
        Source::Token(_) => "token",
    }
}

/// Pick a backend: prefer gh, fall back to a stored device-flow token.
fn resolve_source() -> Result<Source, AppError> {
    if gh::authenticated() {
        return Ok(Source::Gh);
    }
    if let Some(token) = crate::auth::store::load_token()? {
        return Ok(Source::Token(token));
    }
    Err(AppError::Auth("not signed in".into()))
}

fn http_client() -> Result<reqwest::blocking::Client, AppError> {
    reqwest::blocking::Client::builder()
        .user_agent("easiercommit")
        .build()
        .map_err(|e| AppError::Http(e.to_string()))
}

/// Run a GraphQL query through a specific backend. Returns the parsed top-level
/// JSON (`{ data, errors }`).
fn run_graphql(source: &Source, query: &str) -> Result<serde_json::Value, AppError> {
    let body = run_graphql_partial(source, query)?;
    if let Some(errors) = body.get("errors") {
        if !errors.is_null() {
            return Err(AppError::Http(format!("GitHub GraphQL error: {errors}")));
        }
    }
    Ok(body)
}

/// Like `run_graphql`, but errors for single fields (a repository that does not exist) leave the rest usable.
fn run_graphql_partial(source: &Source, query: &str) -> Result<serde_json::Value, AppError> {
    let body: serde_json::Value = match source {
        Source::Gh => {
            let out = gh::graphql_partial(query)?;
            serde_json::from_str(&out).map_err(|e| AppError::Http(e.to_string()))?
        }
        Source::Token(token) => http_client()?
            .post("https://api.github.com/graphql")
            .bearer_auth(token)
            .header("Accept", "application/vnd.github+json")
            .json(&serde_json::json!({ "query": query }))
            .send()
            .map_err(|e| AppError::Http(e.to_string()))?
            .json()
            .map_err(|e| AppError::Http(e.to_string()))?,
    };
    if body.get("data").map_or(true, serde_json::Value::is_null) {
        return Err(AppError::Http(format!("GitHub GraphQL error: {}", body.get("errors").cloned().unwrap_or_default())));
    }
    Ok(body)
}

/// Resolve the active backend and run a query.
fn graphql(query: &str) -> Result<serde_json::Value, AppError> {
    run_graphql(&resolve_source()?, query)
}

/// The account GitHub data is fetched for, and the way to reach it.
pub(crate) struct Session {
    pub login: String,
    source: Source,
}

impl Session {
    pub(crate) fn graphql(&self, query: &str) -> Result<serde_json::Value, AppError> {
        run_graphql(&self.source, query)
    }

    pub(crate) fn graphql_partial(&self, query: &str) -> Result<serde_json::Value, AppError> {
        run_graphql_partial(&self.source, query)
    }
}

/// gh's active account by default, read from gh's local config with no request; `gh auth switch` changes it.
/// Without gh, falls back to the app's device-flow token, whose login costs one request.
pub(crate) fn session() -> Result<Session, AppError> {
    if let Some(login) = gh::active_user() {
        return Ok(Session { login, source: Source::Gh });
    }
    let Some(token) = crate::auth::store::load_token()? else {
        return Err(AppError::Auth(
            "not signed in to GitHub: run `gh auth login` (switch accounts with `gh auth switch`), \
             or sign in from the EasierCommit app"
                .into(),
        ));
    };
    let source = Source::Token(token);
    let body = run_graphql(&source, "{ viewer { login } }")?;
    let login = body["data"]["viewer"]["login"].as_str().unwrap_or_default().to_string();
    if login.is_empty() {
        return Err(AppError::Http("GitHub did not say which account the token belongs to".into()));
    }
    Ok(Session { login, source })
}

const VIEWER_QUERY: &str ="{ viewer { login name avatarUrl createdAt } }";

fn viewer() -> Result<(GithubUser, &'static str), AppError> {
    let source = resolve_source()?;
    let label = source_label(&source);
    let body = run_graphql(&source, VIEWER_QUERY)?;
    let v = &body["data"]["viewer"];
    let created_year = v["createdAt"]
        .as_str()
        .and_then(|s| s.get(0..4))
        .and_then(|y| y.parse::<i32>().ok())
        .unwrap_or(0);
    // Verified emails are REST-only and need the user:email scope; tolerate
    // failure (e.g. gh's default token lacks it) — empty means "can't check".
    let verified_emails = fetch_verified_emails(&source).unwrap_or_default();
    Ok((
        GithubUser {
            login: v["login"].as_str().unwrap_or_default().to_string(),
            name: v["name"].as_str().map(str::to_string),
            avatar_url: v["avatarUrl"].as_str().unwrap_or_default().to_string(),
            verified_emails,
            created_year,
        },
        label,
    ))
}

#[derive(Deserialize)]
struct ApiEmail {
    email: String,
    verified: bool,
}

fn fetch_verified_emails(source: &Source) -> Result<Vec<String>, AppError> {
    let raw = match source {
        Source::Gh => gh::api_get("user/emails")?,
        Source::Token(token) => http_client()?
            .get("https://api.github.com/user/emails")
            .bearer_auth(token)
            .header("Accept", "application/vnd.github+json")
            .send()
            .map_err(|e| AppError::Http(e.to_string()))?
            .error_for_status()
            .map_err(|e| AppError::Http(e.to_string()))?
            .text()
            .map_err(|e| AppError::Http(e.to_string()))?,
    };
    let emails: Vec<ApiEmail> =
        serde_json::from_str(&raw).map_err(|e| AppError::Http(e.to_string()))?;
    Ok(emails
        .into_iter()
        .filter(|e| e.verified)
        .map(|e| e.email)
        .collect())
}

/// Resolve current auth state. Any failure (incl. "not signed in") reports as
/// signed-out rather than erroring, so the UI can simply show the login screen.
pub fn status() -> Result<AuthStatus, AppError> {
    match viewer() {
        Ok((user, label)) => Ok(AuthStatus {
            signed_in: true,
            user: Some(user),
            source: Some(label.to_string()),
        }),
        Err(_) => Ok(AuthStatus {
            signed_in: false,
            user: None,
            source: None,
        }),
    }
}

/// Build the calendar query. With a year, scope to that calendar year via
/// from/to; without, GitHub returns the rolling last year.
fn calendar_query(year: Option<i32>) -> String {
    const INNER: &str = "contributionCalendar { totalContributions weeks { \
        contributionDays { date contributionCount contributionLevel weekday } } }";
    match year {
        Some(y) => format!(
            "{{ viewer {{ contributionsCollection(from: \"{y}-01-01T00:00:00Z\", \
             to: \"{y}-12-31T23:59:59Z\") {{ {INNER} }} }} }}"
        ),
        None => format!("{{ viewer {{ contributionsCollection {{ {INNER} }} }} }}"),
    }
}

#[derive(Deserialize)]
struct RawCalendar {
    #[serde(rename = "totalContributions")]
    total: i64,
    weeks: Vec<RawWeek>,
}

#[derive(Deserialize)]
struct RawWeek {
    #[serde(rename = "contributionDays")]
    days: Vec<RawDay>,
}

#[derive(Deserialize)]
struct RawDay {
    date: String,
    #[serde(rename = "contributionCount")]
    count: i64,
    #[serde(rename = "contributionLevel")]
    level: String,
    weekday: u8,
}

fn level_to_u8(level: &str) -> u8 {
    match level {
        "FIRST_QUARTILE" => 1,
        "SECOND_QUARTILE" => 2,
        "THIRD_QUARTILE" => 3,
        "FOURTH_QUARTILE" => 4,
        _ => 0,
    }
}

pub fn contribution_calendar(year: Option<i32>) -> Result<ContributionCalendar, AppError> {
    let body = graphql(&calendar_query(year))?;
    let node = body["data"]["viewer"]["contributionsCollection"]["contributionCalendar"].clone();
    if node.is_null() {
        return Err(AppError::Http("no contribution data returned".into()));
    }
    let raw: RawCalendar =
        serde_json::from_value(node).map_err(|e| AppError::Http(e.to_string()))?;

    let weeks = raw
        .weeks
        .into_iter()
        .map(|w| ContributionWeek {
            days: w
                .days
                .into_iter()
                .map(|d| ContributionDay {
                    date: d.date,
                    count: d.count,
                    level: level_to_u8(&d.level),
                    weekday: d.weekday,
                })
                .collect(),
        })
        .collect();

    Ok(ContributionCalendar {
        total_contributions: raw.total,
        weeks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live check: shells out to a real authenticated `gh` and parses the
    /// calendar. Run explicitly with `cargo test -- --ignored`.
    #[test]
    #[ignore = "requires an authenticated gh + network"]
    fn fetches_real_calendar() {
        let cal = contribution_calendar(None).expect("calendar");
        let days: usize = cal.weeks.iter().map(|w| w.days.len()).sum();
        assert!(!cal.weeks.is_empty());
        assert!(days > 300, "expected ~365 days, got {days}");
        // A specific past year should also parse.
        let y2024 = contribution_calendar(Some(2024)).expect("2024 calendar");
        assert!(!y2024.weeks.is_empty());
        eprintln!(
            "total={} weeks={} days={}",
            cal.total_contributions,
            cal.weeks.len(),
            days
        );
    }
}
