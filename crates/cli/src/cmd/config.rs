use std::fmt::Write;

use easiercommit_core::config::{cache_dir, config_path, Config};
use easiercommit_core::error::AppError;
use serde::Serialize;

use crate::output::Output;

#[derive(clap::Subcommand)]
pub enum Action {
    /// Print every setting and where settings and caches live.
    Show,
    /// Change one setting.
    Set {
        #[arg(value_enum)]
        key: Key,
        /// max-per-day: a number, 0 turns the limit off. emails: comma-separated, empty clears.
        value: String,
    },
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Key {
    /// Most contributions on one day, GitHub's count plus unpushed commits.
    MaxPerDay,
    /// Author emails that count as you in every repo, besides each repo's user.email.
    Emails,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    config: Config,
    config_path: String,
    cache_dir: String,
}

pub fn run(action: Action, out: &Output) -> Result<(), AppError> {
    let mut config = Config::load()?;
    if let Action::Set { key, value } = action {
        match key {
            Key::MaxPerDay => {
                config.max_per_day = value
                    .trim()
                    .parse()
                    .map_err(|_| AppError::Invalid(format!("max-per-day must be a whole number, got {value:?}")))?;
            }
            Key::Emails => {
                config.emails = value.split(',').map(|e| e.trim().to_string()).filter(|e| !e.is_empty()).collect();
            }
        }
        config.save()?;
    }
    let report = Report {
        config,
        config_path: config_path()?.display().to_string(),
        cache_dir: cache_dir()?.display().to_string(),
    };
    out.emit(&report, || render(&report));
    Ok(())
}

fn render(report: &Report) -> String {
    use crate::style::{pad, paint, BOLD, DIM};
    let key = |k: &str| pad(BOLD, k, 12);
    let mut text = String::new();
    let limit = match report.config.max_per_day {
        0 => "off".to_string(),
        n => format!("{n} per day"),
    };
    let emails = if report.config.emails.is_empty() { "(each repo's user.email)".to_string() } else { report.config.emails.join(", ") };
    let _ = writeln!(text, "{} {limit}", key("max-per-day"));
    let _ = writeln!(text, "{} {emails}", key("emails"));
    let _ = writeln!(text, "{} {} registered {}", key("repos"), report.config.repos.len(), paint(DIM, "(`ec repos list`)"));
    let _ = writeln!(text, "{} {}", key("config"), paint(DIM, &report.config_path));
    let _ = writeln!(text, "{} {}", key("cache"), paint(DIM, &report.cache_dir));
    text
}
