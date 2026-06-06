// Mirrors the serde shapes returned by the Rust `git` commands.
// Field names are camelCase because the Rust structs use
// `#[serde(rename_all = "camelCase")]`.

export interface ChangeEntry {
  path: string
  origPath: string | null
  /** Staged (index) status char: "M", "A", "D", "R", " ", "?" … */
  indexStatus: string
  /** Unstaged (work-tree) status char. */
  worktreeStatus: string
  staged: boolean
  untracked: boolean
  /** Lines added vs HEAD (for untracked files, the whole file's line count). */
  additions: number
  /** Lines deleted vs HEAD. */
  deletions: number
  /** Total line count of the working-tree file; null if deleted/binary/large. */
  loc: number | null
  /** Filesystem last-modified time, epoch ms; null if unavailable. */
  mtimeMs: number | null
}

export interface RepoInfo {
  /** Canonical work-tree root. */
  path: string
  name: string
  currentBranch: string | null
  /** Branch GitHub counts contributions against. */
  defaultBranch: string | null
  head: string | null
  /** Commits reachable from HEAD (current branch); null if no commits yet. */
  commitCount: number | null
  /** Committer time of HEAD, epoch ms; null if no commits yet. */
  lastCommitMs: number | null
  /** Committer time of the first reachable commit, epoch ms; null if no commits yet. */
  firstCommitMs: number | null
  /** Local user.email — must match a verified GitHub email to count. */
  userEmail: string | null
  userName: string | null
  hasRemote: boolean
  /** Normalized https web URL of the first remote, or null. */
  remoteUrl: string | null
  changes: ChangeEntry[]
}

export interface BackdatedCommitArgs {
  repo: string
  files: string[]
  message: string
  /** Git-parseable date; send ISO-8601 with offset, e.g. 2024-03-10T14:30:00+05:30 */
  date: string
  authorName?: string | null
  authorEmail?: string | null
}

export interface CommitResult {
  commit: string
  branch: string | null
}

export interface PushArgs {
  repo: string
  remote?: string | null
  branch?: string | null
}

export interface PushResult {
  output: string
}

/** The serialized form of the Rust `AppError`. Thrown by `invoke()` on failure. */
export interface AppError {
  kind: 'git_spawn' | 'git' | 'not_a_repo' | 'invalid' | 'io'
  message: string
}
