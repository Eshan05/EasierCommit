//! User settings shared by the CLI (and later the app): registered repos, the daily limit and extra author emails.
//! Config lives in the OS config folder, caches in the local data folder. `EASIERCOMMIT_HOME` puts both in one place.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::AppError;

pub const DEFAULT_MAX_PER_DAY: u32 = 25;
pub const DEFAULT_WARN_PER_DAY: u32 = 0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Most contributions on one day: everything GitHub shows plus unpushed commits. 0 turns the limit off.
    pub max_per_day: u32,
    /// A softer threshold below the limit: going past it still commits, with a warning. 0 turns it off.
    pub warn_per_day: u32,
    /// Author emails that count as you in every repo, besides each repo's own `user.email`.
    pub emails: Vec<String>,
    /// Work-tree roots included in day and heatmap views.
    pub repos: Vec<String>,
    /// SSH peers included in account-wide CLI reports.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub peers: BTreeMap<String, PeerConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerConfig {
    pub host: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ssh_config: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Config { max_per_day: DEFAULT_MAX_PER_DAY, warn_per_day: DEFAULT_WARN_PER_DAY, emails: Vec::new(), repos: Vec::new(), peers: BTreeMap::new() }
    }
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home_override() -> Option<PathBuf> {
    env_dir("EASIERCOMMIT_HOME")
}

fn user_home() -> Option<PathBuf> {
    env_dir("HOME").or_else(|| env_dir("USERPROFILE"))
}

fn base_dir(windows_var: &str, xdg_var: &str, fallback: &str) -> Result<PathBuf, AppError> {
    let base = if cfg!(windows) {
        env_dir(windows_var)
    } else {
        env_dir(xdg_var).or_else(|| user_home().map(|h| h.join(fallback)))
    };
    base.map(|b| b.join("easiercommit"))
        .ok_or_else(|| AppError::Io("cannot find a home folder for EasierCommit settings".into()))
}

pub fn config_path() -> Result<PathBuf, AppError> {
    match home_override() {
        Some(home) => Ok(home.join("config.toml")),
        None => Ok(base_dir("APPDATA", "XDG_CONFIG_HOME", ".config")?.join("config.toml")),
    }
}

pub fn cache_dir() -> Result<PathBuf, AppError> {
    match home_override() {
        Some(home) => Ok(home.join("cache")),
        None => Ok(base_dir("LOCALAPPDATA", "XDG_CACHE_HOME", ".cache")?.join("cache")),
    }
}

impl Config {
    /// The warning only means something below an active limit (or on its own when the limit is off).
    pub fn warn_active(&self) -> bool {
        self.warn_per_day > 0 && (self.max_per_day == 0 || self.warn_per_day < self.max_per_day)
    }

    pub fn load() -> Result<Config, AppError> {
        let path = config_path()?;
        match fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text)
                .map_err(|e| AppError::Invalid(format!("{}: {e}", path.display()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(AppError::Io(format!("{}: {e}", path.display()))),
        }
    }

    pub fn save(&self) -> Result<PathBuf, AppError> {
        let path = config_path()?;
        let text = toml::to_string_pretty(self).map_err(|e| AppError::Io(e.to_string()))?;
        write_atomic(&path, text.as_bytes())?;
        Ok(path)
    }
}

/// Writes through a temporary file so a crash never leaves half a file behind.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let io = |e: std::io::Error| AppError::Io(format!("{}: {e}", path.display()));
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(io)?;
    }
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&tmp, bytes).map_err(io)?;
    fs::rename(&tmp, path).map_err(io)
}

/// A short, stable file name for a key such as a repo path. Only used for cache file names.
pub fn cache_key(text: &str) -> String {
    // FNV-1a: stable across Rust versions, unlike the std hasher.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}
