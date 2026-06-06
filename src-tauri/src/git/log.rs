//! Paginated commit log for the graph view. Returns commits with their parent
//! hashes (for lane/edge computation) and decorations (branch/tag refs).

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;

use crate::error::AppError;

use super::run::{run_git, to_refs};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRef {
    pub name: String,
    /// "head" | "branch" | "remote" | "tag"
    pub kind: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    pub hash: String,
    pub short: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    /// Author timestamp, unix seconds.
    pub timestamp: i64,
    pub subject: String,
    pub refs: Vec<CommitRef>,
}

// Field separator \x1f, record separator \x1e — neither appears in git output.
const FORMAT: &str = "%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%D%x1f%s%x1e";

pub fn git_log(repo: &str, limit: u32, skip: u32) -> Result<Vec<Commit>, AppError> {
    let p = PathBuf::from(repo);
    let args: Vec<String> = vec![
        "log".into(),
        "--all".into(),
        "--date-order".into(),
        format!("--max-count={limit}"),
        format!("--skip={skip}"),
        format!("--pretty=format:{FORMAT}"),
    ];

    let out = match run_git(&p, &to_refs(&args)) {
        Ok(out) => out,
        // A repo with no commits yet isn't an error for the graph — it's empty.
        Err(AppError::Git(msg)) if msg.contains("does not have any commits") => {
            return Ok(Vec::new())
        }
        Err(e) => return Err(e),
    };

    Ok(parse_log(&out))
}

// ── Per-commit details (lazy: fetched on hover/expand) ──────────────────────

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    /// Original path for renames/copies (the "from" side).
    pub orig_path: Option<String>,
    /// Single status letter: A | M | D | R | C | T.
    pub status: String,
    pub additions: u32,
    pub deletions: u32,
    /// Binary files report "-"/"-" in numstat.
    pub binary: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetails {
    pub hash: String,
    pub files_changed: u32,
    pub additions: u32,
    pub deletions: u32,
    pub files: Vec<FileChange>,
}

/// Files + line stats for a single commit. Uses `diff-tree --root` so the very
/// first commit shows as additions; `-z` avoids path-quoting ambiguity.
pub fn commit_details(repo: &str, hash: &str) -> Result<CommitDetails, AppError> {
    let p = PathBuf::from(repo);
    let base = ["diff-tree", "--root", "--no-commit-id", "-r", "-z"];

    let mut ns = base.to_vec();
    ns.push("--numstat");
    ns.push(hash);
    let numstat = run_git(&p, &ns)?;

    let mut nm = base.to_vec();
    nm.push("--name-status");
    nm.push(hash);
    let name_status = run_git(&p, &nm)?;

    let counts = parse_numstat_z(&numstat);
    let files = parse_name_status_z(&name_status, &counts);
    let additions = files.iter().map(|f| f.additions).sum();
    let deletions = files.iter().map(|f| f.deletions).sum();

    Ok(CommitDetails {
        hash: hash.to_string(),
        files_changed: files.len() as u32,
        additions,
        deletions,
        files,
    })
}

/// `add\tdel\tpath` per file; renames are `add\tdel\t` then NUL `from` NUL `to`.
/// Returns a map keyed by the (new) path → (additions, deletions, is_binary).
pub(crate) fn parse_numstat_z(raw: &str) -> HashMap<String, (u32, u32, bool)> {
    let toks: Vec<&str> = raw.split('\0').collect();
    let mut map = HashMap::new();
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i].trim_start_matches(['\n', '\r']);
        if t.is_empty() {
            i += 1;
            continue;
        }
        let mut it = t.splitn(3, '\t');
        let (add_s, del_s, path_field) = match (it.next(), it.next(), it.next()) {
            (Some(a), Some(d), Some(p)) => (a, d, p),
            _ => {
                i += 1;
                continue;
            }
        };
        let binary = add_s == "-" || del_s == "-";
        let add = add_s.trim().parse().unwrap_or(0);
        let del = del_s.trim().parse().unwrap_or(0);
        let path = if path_field.is_empty() {
            // Rename/copy: the two following tokens are `from`, `to`.
            let to = toks.get(i + 2).map(|s| s.to_string()).unwrap_or_default();
            i += 3;
            to
        } else {
            i += 1;
            path_field.to_string()
        };
        map.insert(path, (add, del, binary));
    }
    map
}

/// `<status>` NUL `path` (or `R100` NUL `from` NUL `to`). Joined with numstat
/// counts by the new path. Preserves git's file order.
fn parse_name_status_z(raw: &str, counts: &HashMap<String, (u32, u32, bool)>) -> Vec<FileChange> {
    let toks: Vec<&str> = raw.split('\0').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let status_tok = toks[i].trim_start_matches(['\n', '\r']);
        if status_tok.is_empty() {
            i += 1;
            continue;
        }
        let letter = status_tok.chars().next().unwrap_or('M');
        let is_rename = letter == 'R' || letter == 'C';
        let (path, orig) = if is_rename {
            let from = toks.get(i + 1).map(|s| s.to_string());
            let to = toks.get(i + 2).map(|s| s.to_string()).unwrap_or_default();
            i += 3;
            (to, from)
        } else {
            let path = toks.get(i + 1).map(|s| s.to_string()).unwrap_or_default();
            i += 2;
            (path, None)
        };
        if path.is_empty() {
            continue;
        }
        let (additions, deletions, binary) = counts.get(&path).copied().unwrap_or((0, 0, false));
        out.push(FileChange {
            status: letter.to_string(),
            path,
            orig_path: orig,
            additions,
            deletions,
            binary,
        });
    }
    out
}

fn parse_log(raw: &str) -> Vec<Commit> {
    let mut commits = Vec::new();
    for record in raw.split('\u{1e}') {
        let record = record.trim_start_matches('\n');
        if record.is_empty() {
            continue;
        }
        let f: Vec<&str> = record.split('\u{1f}').collect();
        if f.len() < 8 {
            continue;
        }
        commits.push(Commit {
            hash: f[0].to_string(),
            short: f[1].to_string(),
            parents: f[2].split_whitespace().map(str::to_string).collect(),
            author: f[3].to_string(),
            email: f[4].to_string(),
            timestamp: f[5].trim().parse().unwrap_or(0),
            refs: parse_refs(f[6]),
            subject: f[7].to_string(),
        });
    }
    commits
}

fn parse_refs(decoration: &str) -> Vec<CommitRef> {
    let mut refs = Vec::new();
    for token in decoration.split(", ") {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let (name, kind) = if let Some(rest) = token.strip_prefix("tag: ") {
            (rest.to_string(), "tag")
        } else if let Some(rest) = token.strip_prefix("HEAD -> ") {
            (rest.to_string(), "head")
        } else if token == "HEAD" {
            ("HEAD".to_string(), "head")
        } else if token.contains('/') {
            (token.to_string(), "remote")
        } else {
            (token.to_string(), "branch")
        };
        refs.push(CommitRef {
            name,
            kind: kind.to_string(),
        });
    }
    refs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_records_fields_and_refs() {
        let raw = "h1\u{1f}h1s\u{1f}p1 p2\u{1f}Ann\u{1f}a@x.com\u{1f}1780593388\u{1f}HEAD -> main, origin/main, tag: v1\u{1f}Subject one\u{1e}\nh2\u{1f}h2s\u{1f}\u{1f}Bob\u{1f}b@x.com\u{1f}1780548796\u{1f}\u{1f}Root\u{1e}";
        let got = parse_log(raw);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].parents, vec!["p1", "p2"]);
        assert_eq!(got[0].subject, "Subject one");
        assert_eq!(got[0].refs.len(), 3);
        assert_eq!(got[0].refs[0].kind, "head");
        assert_eq!(got[0].refs[0].name, "main");
        assert_eq!(got[0].refs[2].kind, "tag");
        assert!(got[1].parents.is_empty());
        assert!(got[1].refs.is_empty());
    }

    #[test]
    fn merges_numstat_and_name_status_with_rename() {
        // A normal modify (M), a rename (R), and a binary add.
        let numstat =
            "3\t1\tsrc/b.ts\010\t2\t\0src/old.ts\0src/new.ts\0-\t-\timg.png\0";
        let name_status = "M\0src/b.ts\0R100\0src/old.ts\0src/new.ts\0A\0img.png\0";

        let counts = parse_numstat_z(numstat);
        let files = parse_name_status_z(name_status, &counts);

        assert_eq!(files.len(), 3);
        assert_eq!(files[0].path, "src/b.ts");
        assert_eq!(files[0].status, "M");
        assert_eq!((files[0].additions, files[0].deletions), (3, 1));

        assert_eq!(files[1].path, "src/new.ts");
        assert_eq!(files[1].orig_path.as_deref(), Some("src/old.ts"));
        assert_eq!(files[1].status, "R");
        assert_eq!((files[1].additions, files[1].deletions), (10, 2));

        assert_eq!(files[2].path, "img.png");
        assert!(files[2].binary);
        assert_eq!((files[2].additions, files[2].deletions), (0, 0));
    }
}
