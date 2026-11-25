use std::fs;
use std::path::Path;
use std::process::ExitCode;

use easiercommit_core::error::AppError;
use serde::Serialize;

use crate::style::{paint, BAD, WARN};

/// Exit codes callers can branch on. Clap itself exits 2 for usage errors.
pub mod code {
    pub const FAILED: u8 = 1;
    pub const INVALID: u8 = 3;
    pub const NOT_A_REPO: u8 = 4;
    pub const GIT: u8 = 5;
    pub const LIMIT: u8 = 6;
}

pub struct Output {
    pub json: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Format {
    Text,
    Json,
    Toml,
    Svg,
    Html,
}

impl Format {
    /// The format a file name asks for, e.g. `heatmap.html`.
    pub fn from_path(path: &Path) -> Option<Format> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "json" => Some(Format::Json),
            "toml" => Some(Format::Toml),
            "svg" => Some(Format::Svg),
            "html" | "htm" => Some(Format::Html),
            "txt" => Some(Format::Text),
            _ => None,
        }
    }

    /// Explicit `--format`, else the output file's extension, else JSON under `--json`, else text.
    pub fn pick(explicit: Option<Format>, file: Option<&Path>, json: bool) -> Format {
        explicit
            .or_else(|| file.and_then(Format::from_path))
            .unwrap_or(if json { Format::Json } else { Format::Text })
    }
}

pub fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string_pretty(value).expect("output serializes") + "\n"
}

pub fn to_toml<T: Serialize>(value: &T) -> Result<String, AppError> {
    toml::to_string_pretty(value).map_err(|e| AppError::Io(format!("cannot write TOML: {e}")))
}

/// Prints `text`, or writes it to `file` and says so on stderr.
pub fn deliver(text: &str, file: Option<&Path>) -> Result<(), AppError> {
    match file {
        Some(path) => {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                fs::create_dir_all(dir).map_err(|e| AppError::Io(format!("{}: {e}", dir.display())))?;
            }
            // A file is never a terminal: keep it plain.
            let plain = anstream::adapter::strip_str(text).to_string();
            fs::write(path, plain).map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;
            eprintln!("ec: wrote {}", path.display());
            Ok(())
        }
        None => {
            anstream::print!("{text}");
            Ok(())
        }
    }
}

pub fn warn(warnings: &[String]) {
    for warning in warnings {
        anstream::eprintln!("ec: {} {warning}", paint(WARN, "warning:"));
    }
}

impl Output {
    /// In JSON mode prints `value`; otherwise prints the text `render` builds.
    pub fn emit<T: Serialize>(&self, value: &T, render: impl FnOnce() -> String) {
        if self.json {
            print!("{}", to_json(value));
        } else {
            anstream::print!("{}", render());
        }
    }

    pub fn fail(&self, error: &AppError) -> ExitCode {
        if self.json {
            println!("{}", serde_json::json!({ "error": error }));
        } else {
            anstream::eprintln!("{} {error}", paint(BAD, "ec:"));
        }
        ExitCode::from(exit_code(error))
    }
}

fn exit_code(error: &AppError) -> u8 {
    match error {
        AppError::Invalid(_) => code::INVALID,
        AppError::NotARepo(_) => code::NOT_A_REPO,
        AppError::Git(_) | AppError::GitSpawn(_) => code::GIT,
        AppError::Limit(_) => code::LIMIT,
        _ => code::FAILED,
    }
}
