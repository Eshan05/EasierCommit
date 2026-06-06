// Mirrors the Rust `git::log::Commit` (camelCase).

export type RefKind = 'head' | 'branch' | 'remote' | 'tag'

export interface CommitRef {
  name: string
  kind: RefKind
}

export interface Commit {
  hash: string
  short: string
  parents: string[]
  author: string
  email: string
  /** Author timestamp, unix seconds. */
  timestamp: number
  subject: string
  refs: CommitRef[]
}

export interface FileChange {
  path: string
  origPath: string | null
  /** A | M | D | R | C | T */
  status: string
  additions: number
  deletions: number
  binary: boolean
}

export interface CommitDetails {
  hash: string
  filesChanged: number
  additions: number
  deletions: number
  files: FileChange[]
}
