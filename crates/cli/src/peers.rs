use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use easiercommit_core::activity::{LocalCommit, RepoActivity};
use easiercommit_core::config::{cache_key, PeerConfig};
use easiercommit_core::error::AppError;
use easiercommit_core::github::contributions::invalidate_days;
use easiercommit_core::github::repos::{github_slug, remote_host};
use serde::{Deserialize, Serialize};

use crate::cmd::unpushed::branches_of;
use crate::gather::{gather_local, Gathered, Scope};

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_PEERS: usize = 8;
const DEADLINE: Duration = Duration::from_secs(35);
const SNAPSHOT_COMMAND: &str = "ec peer snapshot --json";

#[derive(clap::Args)]
pub struct PeerArgs {
    /// Use only this machine's repositories.
    #[arg(long, conflicts_with = "require_live")]
    local: bool,
    /// Fail unless every configured peer returns a complete live inventory.
    #[arg(long, conflicts_with = "offline")]
    require_live: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Local,
    Refresh,
    RequireLive,
    Cached,
}

impl PeerArgs {
    pub fn mode(&self, offline: bool) -> Mode {
        if self.local {
            Mode::Local
        } else if self.require_live {
            Mode::RequireLive
        } else if offline {
            Mode::Cached
        } else {
            Mode::Refresh
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    pub machine: String,
    pub branches: Vec<String>,
}

pub type Placements = BTreeMap<(String, String), Vec<Placement>>;

pub fn locations<'a>(placements: &'a Placements, repo: &str, sha: &str) -> &'a [Placement] {
    placements
        .get(&(repo.into(), sha.into()))
        .map(Vec::as_slice)
        .unwrap_or_default()
}

pub fn label(locations: &[Placement]) -> String {
    locations
        .iter()
        .map(|p| p.machine.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    name: String,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    observed_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    age_seconds: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

impl Status {
    pub fn cached_name(&self) -> Option<&str> {
        (self.state == "cached").then_some(&self.name)
    }
}

pub fn summary(statuses: &[Status]) -> String {
    if statuses.is_empty() {
        return String::new();
    }
    let mut text = String::from("Sources: local");
    for status in statuses {
        text.push_str(&format!(" · {}: {}", status.name, status.state));
        if let Some(age) = status.age_seconds.filter(|_| status.state == "cached") {
            text.push_str(&format!(" ({age}s old)"));
        }
    }
    text.push('\n');
    text
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    version: u32,
    skipped_repos: usize,
    repos: Vec<WireRepo>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireRepo {
    id: String,
    name: String,
    github: Option<String>,
    other_host: Option<String>,
    has_remote: bool,
    default_branch: Option<String>,
    commits: Vec<LocalCommit>,
    branches: BTreeMap<String, Vec<String>>,
}

#[derive(Serialize, Deserialize)]
struct Cached {
    observed_at: DateTime<Utc>,
    snapshot: Snapshot,
}

/// The serving side scans registered repositories only and never queries peers or GitHub.
pub fn export() -> Result<String, AppError> {
    let gathered = gather_local("", Scope::Registered)?;
    let snapshot = Snapshot {
        version: VERSION,
        skipped_repos: gathered.warnings.len(),
        repos: gathered
            .repos
            .into_iter()
            .map(|repo| {
                let push_url = repo.push_url.as_deref();
                let github = push_url
                    .and_then(github_slug)
                    .map(|slug| slug.to_ascii_lowercase());
                let other_host = push_url.and_then(remote_host).filter(|_| github.is_none());
                let branches = local_branches(&repo);
                WireRepo {
                    id: cache_key(&repo.common_dir),
                    name: clean(repo.name),
                    github,
                    other_host,
                    has_remote: push_url.is_some(),
                    default_branch: repo.default_branch.map(clean),
                    commits: repo
                        .commits
                        .into_iter()
                        .map(|mut c| {
                            c.subject = clean(c.subject);
                            c
                        })
                        .collect(),
                    branches,
                }
            })
            .collect(),
    };
    let json = serde_json::to_string(&snapshot).map_err(|e| AppError::Io(e.to_string()))?;
    if json.len() as u64 > MAX_BYTES {
        return Err(AppError::Io("peer inventory exceeds 32 MiB".into()));
    }
    Ok(json)
}

fn clean(value: String) -> String {
    value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn local_branches(repo: &RepoActivity) -> BTreeMap<String, Vec<String>> {
    if repo.commits.iter().all(|commit| commit.pushed) {
        BTreeMap::new()
    } else {
        let selected: BTreeSet<_> = repo
            .commits
            .iter()
            .filter(|c| !c.pushed)
            .map(|c| &c.sha)
            .collect();
        let mut branches = branches_of(Path::new(&repo.repo));
        branches.retain(|sha, _| selected.contains(sha));
        branches
    }
}

impl Snapshot {
    fn validate(&self) -> Result<(), String> {
        if self.version != VERSION {
            return Err(format!("unsupported snapshot version {}", self.version));
        }
        let valid_text = |s: &str| !s.chars().any(char::is_control);
        let valid_hex = |s: &str, lengths: &[usize]| {
            lengths.contains(&s.len())
                && s.bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        };
        let mut ids = BTreeSet::new();
        for repo in &self.repos {
            let mut shas = BTreeSet::new();
            if !valid_hex(&repo.id, &[16])
                || !ids.insert(&repo.id)
                || !valid_text(&repo.name)
                || repo
                    .default_branch
                    .as_deref()
                    .is_some_and(|b| !valid_text(b))
                || repo.github.as_ref().is_some_and(|slug| {
                    github_slug(&format!("https://github.com/{slug}")).as_deref() != Some(slug)
                        || slug != &slug.to_ascii_lowercase()
                })
                || repo.other_host.as_ref().is_some_and(|host| {
                    !host.contains('.')
                        || !host
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
                })
                || (!repo.has_remote && (repo.github.is_some() || repo.other_host.is_some()))
                || (repo.github.is_some() && repo.other_host.is_some())
            {
                return Err("invalid repository metadata in peer inventory".into());
            }
            for commit in &repo.commits {
                if !valid_hex(&commit.sha, &[40, 64])
                    || !shas.insert(&commit.sha)
                    || DateTime::parse_from_rfc3339(&commit.date).is_err()
                    || !valid_text(&commit.subject)
                {
                    return Err("invalid commit metadata in peer inventory".into());
                }
            }
            for (sha, branches) in &repo.branches {
                if !valid_hex(sha, &[40, 64]) || !branches.iter().all(|branch| valid_text(branch)) {
                    return Err("invalid branch metadata in peer inventory".into());
                }
            }
        }
        Ok(())
    }
}

fn valid_alias(value: &str) -> bool {
    (1..=100).contains(&value.len())
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn fetch(peer: &PeerConfig) -> Result<Snapshot, String> {
    let deadline = Instant::now() + DEADLINE;
    let mut ssh = Command::new("ssh");
    if let Some(config) = &peer.ssh_config {
        ssh.arg("-F").arg(config);
    }
    let mut child = ssh
        .args([
            "-n",
            "-T",
            "-o",
            "BatchMode=yes",
            "-o",
            "StrictHostKeyChecking=yes",
            "-o",
            "ConnectTimeout=8",
            "-o",
            "ServerAliveInterval=5",
            "-o",
            "ServerAliveCountMax=2",
            "-o",
            "ClearAllForwardings=yes",
            "-o",
            "ForwardAgent=no",
            "-o",
            "ControlMaster=no",
            "-o",
            "ControlPath=none",
            "--",
            &peer.host,
            SNAPSHOT_COMMAND,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start ssh: {}", e.kind()))?;

    let stdout = child.stdout.take().expect("piped stdout");
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut output = Vec::new();
        let result = stdout
            .take(MAX_BYTES + 1)
            .read_to_end(&mut output)
            .map(|_| output);
        let _ = tx.send(result);
    });
    let result = (|| {
        let output = rx
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| "SSH inventory timed out".to_string())?
            .map_err(|_| "could not read SSH inventory".to_string())?;
        if output.len() as u64 > MAX_BYTES {
            return Err("peer inventory exceeds 32 MiB".into());
        }
        loop {
            match child
                .try_wait()
                .map_err(|_| "could not wait for ssh".to_string())?
            {
                Some(status) if status.success() => break,
                Some(status) => return Err(format!("SSH inventory failed ({status})")),
                None if Instant::now() >= deadline => return Err("SSH inventory timed out".into()),
                None => thread::sleep(Duration::from_millis(15)),
            }
        }
        let snapshot: Snapshot = serde_json::from_slice(&output).map_err(|_| {
            "invalid SSH inventory JSON; check that the peer runs the current ec".to_string()
        })?;
        snapshot.validate()?;
        Ok(snapshot)
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn read_cache(path: &Path) -> Option<Cached> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_BYTES + 4096)
        .read_to_end(&mut bytes)
        .ok()?;
    let cached: Cached = serde_json::from_slice(&bytes).ok()?;
    cached.snapshot.validate().ok()?;
    Some(cached)
}

fn save_cache(path: &Path, cached: &Cached) -> Result<(), AppError> {
    let dir = path.parent().expect("cache parent");
    let save = || -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut tmp, cached)?;
        tmp.flush()?;
        tmp.persist(path)?;
        Ok(())
    };
    save().map_err(|e| AppError::Io(format!("could not save peer cache: {}", e.kind())))
}

fn cache_file(cache: &Path, name: &str, peer: &PeerConfig) -> std::path::PathBuf {
    let config = peer
        .ssh_config
        .as_ref()
        .map(|path| path.to_string_lossy())
        .unwrap_or_default();
    cache.join("peers").join(format!(
        "{name}-{}.json",
        cache_key(&format!("{}\n{config}", peer.host))
    ))
}

fn changed_pushed_days(old: Option<&Snapshot>, new: &Snapshot) -> Vec<String> {
    let pushed = |snapshot: &Snapshot| {
        snapshot
            .repos
            .iter()
            .flat_map(|repo| {
                repo.commits
                    .iter()
                    .filter(|c| c.pushed)
                    .map(|c| ((repo.id.clone(), c.sha.clone()), c.day().to_string()))
            })
            .collect::<BTreeMap<_, _>>()
    };
    let old = old.map(pushed).unwrap_or_default();
    let new = pushed(new);
    old.iter()
        .filter(|(key, _)| !new.contains_key(*key))
        .chain(new.iter().filter(|(key, _)| !old.contains_key(*key)))
        .map(|(_, day)| day.clone())
        .collect()
}

struct Source {
    status: Status,
    inventory: Option<Cached>,
    warnings: Vec<String>,
    changed_days: Vec<String>,
}

fn source(cache: &Path, name: &str, peer: &PeerConfig, mode: Mode) -> Source {
    let file = cache_file(cache, name, peer);
    let previous = read_cache(&file);
    let mut changed_days = Vec::new();
    let mut warnings = Vec::new();
    let (state, inventory, detail) = if mode == Mode::Cached {
        (
            if previous.is_some() {
                "cached"
            } else {
                "unavailable"
            },
            previous,
            Some("offline mode".into()),
        )
    } else {
        match fetch(peer) {
            Ok(snapshot) if snapshot.skipped_repos == 0 => {
                changed_days =
                    changed_pushed_days(previous.as_ref().map(|p| &p.snapshot), &snapshot);
                let data = Cached {
                    observed_at: Utc::now(),
                    snapshot,
                };
                if let Err(error) = save_cache(&file, &data) {
                    warnings.push(format!("{name}: {error}"));
                }
                ("live", Some(data), None)
            }
            Ok(snapshot) => {
                let detail = Some(format!(
                    "{} registered repositories could not be scanned",
                    snapshot.skipped_repos
                ));
                if previous.is_some() {
                    ("cached", previous, detail)
                } else {
                    (
                        "partial",
                        Some(Cached {
                            observed_at: Utc::now(),
                            snapshot,
                        }),
                        detail,
                    )
                }
            }
            Err(error) => (
                if previous.is_some() {
                    "cached"
                } else {
                    "unavailable"
                },
                previous,
                Some(error),
            ),
        }
    };
    let observed_at = inventory.as_ref().map(|data| data.observed_at);
    let age_seconds = observed_at.map(|t| (Utc::now() - t).num_seconds().max(0));
    Source {
        status: Status {
            name: name.into(),
            state,
            observed_at,
            age_seconds,
            detail,
        },
        inventory,
        warnings,
        changed_days,
    }
}

pub fn include(gathered: &mut Gathered, cache: &Path, mode: Mode) -> Result<(), AppError> {
    let peers = &gathered.config.peers;
    if mode == Mode::Local || peers.is_empty() {
        return Ok(());
    }
    if peers.len() > MAX_PEERS {
        return Err(AppError::Invalid(format!(
            "configure at most {MAX_PEERS} SSH peers"
        )));
    }
    let mut names = BTreeSet::new();
    for (name, peer) in peers {
        if !names.insert(name.to_ascii_lowercase())
            || !valid_alias(name)
            || name.eq_ignore_ascii_case("local")
            || !valid_alias(&peer.host)
            || peer
                .ssh_config
                .as_ref()
                .is_some_and(|path| !path.is_absolute())
        {
            return Err(AppError::Invalid(
                "peer names and SSH hosts must be aliases; ssh_config must be absolute".into(),
            ));
        }
    }
    let sources = thread::scope(|threads| {
        let handles: Vec<_> = peers
            .iter()
            .map(|(name, peer)| threads.spawn(move || source(cache, name, peer, mode)))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("peer inventory worker"))
            .collect::<Vec<_>>()
    });
    if mode == Mode::RequireLive {
        let failed: Vec<_> = sources
            .iter()
            .filter(|s| s.status.state != "live")
            .map(|s| {
                format!(
                    "{}: {}",
                    s.status.name,
                    s.status.detail.as_deref().unwrap_or(s.status.state)
                )
            })
            .collect();
        if !failed.is_empty() {
            return Err(AppError::Io(format!(
                "live peer inventory required: {}",
                failed.join("; ")
            )));
        }
    }
    let mut merge = Merge::default();
    for repo in std::mem::take(&mut gathered.repos) {
        let branches = local_branches(&repo);
        merge.insert(repo, "local", branches);
    }
    for mut source in sources {
        invalidate_days(cache, &source.changed_days);
        let name = &source.status.name;
        gathered.warnings.append(&mut source.warnings);
        if let Some(detail) = &source.status.detail {
            gathered.warnings.push(format!(
                "{name}: {} inventory ({detail})",
                source.status.state
            ));
        }
        if let Some(inventory) = source.inventory {
            for repo in inventory.snapshot.repos {
                let path = format!("{name}/{}/{}", repo.id, repo.name);
                let push_url = if let Some(slug) = repo.github {
                    Some(format!("https://github.com/{slug}"))
                } else if let Some(host) = repo.other_host {
                    Some(format!("https://{host}"))
                } else {
                    repo.has_remote.then(|| ".".to_string())
                };
                merge.insert(
                    RepoActivity {
                        repo: path.clone(),
                        name: repo.name,
                        commits: repo.commits,
                        from_cache: source.status.state == "cached",
                        missing_author: false,
                        changed_days: Vec::new(),
                        common_dir: path,
                        default_branch: repo.default_branch,
                        push_url,
                        not_counted: None,
                    },
                    name,
                    repo.branches,
                );
            }
        }
        gathered.peers.push(source.status);
    }
    gathered.repos = merge.repos;
    gathered.placements = merge.placements;
    Ok(())
}

#[derive(Default)]
struct Merge {
    repos: Vec<RepoActivity>,
    keys: HashMap<String, (usize, HashMap<String, usize>)>,
    placements: Placements,
}

impl Merge {
    fn insert(
        &mut self,
        mut repo: RepoActivity,
        machine: &str,
        mut branches: BTreeMap<String, Vec<String>>,
    ) {
        let slug = repo.push_url.as_deref().and_then(github_slug);
        let key = slug
            .map(|slug| format!("github:{}", slug.to_ascii_lowercase()))
            .unwrap_or_else(|| format!("local:{machine}:{}", repo.common_dir));
        let incoming = std::mem::take(&mut repo.commits);
        let default = repo.default_branch.clone();
        let (index, commits) = self.keys.entry(key).or_insert_with(|| {
            let index = self.repos.len();
            self.repos.push(repo);
            (index, HashMap::new())
        });
        let merged = &mut self.repos[*index];
        if merged.default_branch.is_none() {
            merged.default_branch = default;
        }
        for commit in incoming {
            let on = branches.remove(&commit.sha).unwrap_or_default();
            place(&mut self.placements, &merged.repo, &commit.sha, machine, on);
            if let Some(index) = commits.get(&commit.sha) {
                let existing = &mut merged.commits[*index];
                existing.pushed |= commit.pushed;
                existing.counts_after_push =
                    !existing.pushed && (existing.counts_after_push || commit.counts_after_push);
            } else {
                commits.insert(commit.sha.clone(), merged.commits.len());
                merged.commits.push(commit);
            }
        }
    }
}

fn place(placements: &mut Placements, repo: &str, sha: &str, machine: &str, branches: Vec<String>) {
    let sources = placements.entry((repo.into(), sha.into())).or_default();
    if let Some(existing) = sources.iter_mut().find(|p| p.machine == machine) {
        existing.branches.extend(branches);
        existing.branches.sort();
        existing.branches.dedup();
    } else {
        sources.push(Placement {
            machine: machine.into(),
            branches,
        });
    }
}
