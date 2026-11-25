# EasierCommit

<div align="center">
  <img src='./EC.png' alt='EasierCommit app screenshot' width='600' />
  <h3 align="center">Desktop App For Granular Commits</h3>
  <p>
    EasierCommit lets you stage and commit from multiple local repositories at once, queue planned commits, and inspect history from a single dashboard with a GitHub-aware workflow. The <code>ec</code> command-line tool brings the same commits, plus your contribution heatmap, to the terminal and to AI agents.
  </p>

</div>

## 🍁 Overview

Vue + Tauri application. It combines source-control scanning, commit planning, a git graph explorer, and contribution activity visuals in one window. Optimized for local Git workspaces and is intentionally lightweight on setup while still supporting:

- Multiple open repositories in one session
- Multi-repo or multi-step commit planning with queue execution
- Context-rich commit review before writing history
- GitHub-backed auth + contribution timeline context

### 💻 Technologies

[![Vue](https://skillicons.dev/icons?i=vue 'Vue')](https://vuejs.org/ 'Vue') [![Tauri](https://skillicons.dev/icons?i=tauri 'Tauri')](https://tauri.app/ 'Tauri') [![Typescript](https://skillicons.dev/icons?i=ts 'Typescript')](https://www.typescriptlang.org/ 'Typescript') [![Rust](https://skillicons.dev/icons?i=rust 'Rust')](https://www.rust-lang.org/ 'Rust') [![Tailwind CSS](https://skillicons.dev/icons?i=tailwind 'Tailwind CSS')](https://tailwindcss.com/ 'Tailwind CSS') [![Vite](https://skillicons.dev/icons?i=vite 'Vite')](https://vite.dev/ 'Vite')

- **Frontend**: Vue 3 + TypeScript, Pinia, Tailwind CSS
- **Desktop shell**: Tauri v2 + Rust commands
- **Shared core**: a Rust crate (`crates/core`) that both the desktop app and the `ec` CLI call, so they share one commit path
- **Git integration**: Native `git` execution for status, commit, and push and `gh` CLI for authentication context and GitHub API interactions
- **Graph rendering**: Custom computed lane layout and virtualized rows
- **Data and UI helpers**: TanStack Query, Reka UI, Lucide icons, Date libraries

## 🚀 Features

- 🗂️ **Manage multiple repositories** in one session and keep workspace state across restarts
- 📁 **Review changed files** with fast sorting, filtering, and grouping by status, path, extension, and timestamp
- ✍️ **Compose commit messages** with custom dates and times, then commit selected files per repository
- 🗓️ **Queue planned commits** and reorder, edit, or run them with a clear preview before pushing
- 📈 **Visualize commit history** in a lane-based graph with paginated rows and lazy loading
- 🔥 **Pick commit timing** from a GitHub-style activity timeline
- 🔐 **Sign in with GitHub** context to validate identity before committing
- ⌨️ **Navigate by keyboard** between panels and trigger actions with global shortcuts
- ✅ **Detect stale changes** that can invalidate queued work
- 🧩 **Execute across repositories** while keeping per-repo context isolated
- 🖥️ **Commit from the terminal** with `ec` and check your heatmap without opening GitHub

## 🧭 Usage

1. Open the app.
2. Sign in with GitHub (or use a pre-authenticated GitHub CLI context).
3. Add one or more repository folders from the source-control panel.
4. Pick files, write a message, set the commit date/time, then queue or commit.
5. Review and confirm the planned commit set, then run commit/push.
6. Use the graph and heatmap panes to inspect recent activity and navigate commit history.

## ⌨️ Keyboard Workflow

- `?` — show keyboard shortcuts panel
- `Alt + R` — open repository picker
- `Alt + 1/2/3/4` — focus heatmap, graph, source control, composer
- `Ctrl + 1..9` — switch active repository
- `/` — focus source-control filter input
- Plus more

## 🖥️ Command Line (`ec`)

`ec` is a command-line tool that lets coding agents like Claude Code or Codex do what the app does: Make commits on chosen dates and check your GitHub contribution graph. It shares the app's settings, so you can switch between the app and an agent on the same work.

| Command | What it does |
|---|---|
| `ec status` | Changed files with line counts |
| `ec commit <FILE>... -m <MSG> --at <DATE>` | Commit files at a date, within the daily limit |
| `ec day [DATE]` | Everything on one day across your repos |
| `ec heatmap` | Contribution calendar, now and after a push |
| `ec unpushed` | Unpushed commits and whether they will count |
| `ec repos` | Choose which repos are included |
| `ec config` | Daily limit, warning threshold and author emails |

## Cross-machine CLI reports

Install the same `ec` build on each machine. On each peer, use `ec repos list`
to check coverage and register every repository you want to include with
`ec repos add <path>`. Each peer uses its own Git author and configured email
aliases to identify your commits. A peer exports its registered repos regardless
of its SSH session's working directory.

Set up a key-authenticated OpenSSH host alias with a verified host key. Any SSH
transport works, including a Tailcat `ProxyCommand`. Confirm that
`ssh <alias> ec peer snapshot --json` works in a non-interactive shell. On the
reporting machine, find the settings file with `ec config show` and add a table
for each peer:

```toml
[peers.windows]
host = "tailcat-windows"
# Optional when the alias is in the normal OpenSSH config:
ssh_config = "/absolute/path/to/ssh/config"
```

`ec unpushed`, `ec day`, and `ec heatmap` refresh configured peers in
parallel, with a 35-second deadline per peer. If a peer is unreachable or
returns an incomplete inventory, the report marks its last complete snapshot
as cached and shows its age. A peer with neither a live inventory nor a cache
is marked unavailable. A first, incomplete response is labeled partial and is
not saved. Use `--require-live` to fail unless every peer reports live,
`--offline` for saved inventories and known pushed history without network
calls, or `--local` to report on this machine alone. `--only-repo` stays local.
JSON reports include peer status, observation time, and age when available.

When `ec day` or `ec heatmap` uses a cached peer inventory, the Mac checks
whether each cached commit that could add a contribution has reached its
GitHub default branch. A commit already on GitHub is excluded from the
after-push addition even if its contribution has still to appear on GitHub.
An unverified cached commit is listed separately and leaves that day's limit
status unknown. Offline mode runs no GitHub checks, so those commits remain
unverified.

Matching GitHub push destinations are grouped by normalized owner and repo
name, and their commits by full SHA. A local remote-tracking ref on any copy
is evidence that a shared commit was pushed. Branch locations stay attached
to their machine in the unpushed report. Repos without a recognized GitHub
destination retain separate identities. Run Git's normal fetch workflow on
each machine when you need up-to-date remote-tracking refs. GitHub's contribution
baseline is fetched once by the reporting machine using its active account.

The SSH command exports commit subjects, timestamps, SHAs, branch names and
repository identifiers. It leaves out source files, raw remote URLs, and local
checkout paths. Last successful inventories are stored under `peers/` in the
CLI cache directory. Install peers only where you want this metadata shared.
Cross-machine reporting does not change desktop behavior or `ec commit`'s
local commit guard.

## ⚙️ Setup

### Prerequisites

- Node.js
- Git (on PATH)
- Rust/Cargo (for Tauri desktop commands)
- GitHub CLI (`gh`)

### Install and run

```bash
git clone https://github.com/<you>/easiercommit
cd easiercommit
pnpm install
```
```bash
pnpm dev # Only Vue
pnpm tauri dev # Desktop App
pnpm tauri build # Installer / EXE
```
```bash
cargo install --path crates/cli # The ec CLI
cargo test --workspace --exclude app # Core and CLI tests
```

## 🧪 Additional Notes

- `.env` configuration is not required for core usage.
- The project is intended to run against local Git repositories and your own GitHub identity.
- GitHub numbers come from `gh`'s active account; switch with `gh auth switch`. Without `gh`, the app's device-flow sign-in is used.
- `ec` keeps its settings in `config.toml` under the OS config folder (`%APPDATA%\easiercommit` on Windows) and caches under the OS cache folder; `ec config show` prints both. `EASIERCOMMIT_HOME` moves them.
- Contributions are welcome!

## 🧠 Backend Architecture

Vue uses `src/lib/tauri.ts` as the single IPC entry point and invokes Rust commands registered in `src-tauri/src/lib.rs`. Those commands, and the `ec` CLI, delegate to the `git`, `github`, and `auth` domains in the shared `easiercommit-core` crate.

```mermaid
flowchart LR
  U["Vue Features (Composer, Repo List, Graph, Heatmap)"]
  TS["Typed IPC layer<br/>src/lib/tauri.ts<br/>@tauri-apps/api/invoke"]
  TR["Tauri runtime<br/>src-tauri/src/lib.rs<br/>invoke_handler"]
  CMD["commands::git<br/>commands::auth<br/>commands::github"]
  EC["ec CLI<br/>crates/cli/src/{main,gather}.rs<br/>cmd/*, render/*"]
  subgraph CORE["easiercommit-core (crates/core)"]
    GIT_MOD["git domain<br/>src/git/{run,repo,commit,log}.rs"]
    GH_MOD["github domain<br/>src/github/{mod,gh,contributions,repos}.rs"]
    AUTH_MOD["auth domain<br/>src/auth/{flow,store}.rs"]
    ACT["activity + heatmap<br/>src/{activity,heatmap,config}.rs"]
    ERR["AppError<br/>src/error.rs"]
  end
  GT["git CLI"]
  GH["GitHub CLI (gh)"]
  API["GitHub GraphQL / REST"]
  KC["OS keychain (keyring)"]

  U --> TS --> TR --> CMD
  CMD --> GIT_MOD
  CMD --> GH_MOD
  CMD --> AUTH_MOD
  EC --> GIT_MOD
  EC --> GH_MOD
  EC --> ACT
  ACT --> GT
  GIT_MOD --> GT
  GH_MOD --> GH
  GH_MOD --> API
  AUTH_MOD --> KC
  CMD --> ERR
```

#### 1) GitHub authentication + Contribution data

```mermaid
sequenceDiagram
  autonumber
  participant UI as Frontend (Auth Store)
  participant AC as commands::auth
  participant GH as github::status/resolve_source
  participant CLI as gh CLI
  participant API as github.com endpoints
  participant KC as keyring

  UI->>AC: auth_status()
  AC->>GH: status()
  GH->>CLI: gh auth status
  alt gh authenticated
    CLI-->>GH: status ok
    GH->>CLI: gh api graphql + user/emails
  else gh unavailable or logged out
    GH->>KC: load_token()
    KC-->>GH: token | none
    GH->>API: GraphQL / REST with bearer token
  end
  GH-->>AC: AuthStatus{signedIn,user,source}
  AC-->>UI: signed in / signed out

  Note over UI,AC: Optional fallback: Device Flow
  UI->>AC: start_device_flow()
  AC->>API: POST /login/device/code
  AC-->>UI: device_code + user_code + verification URI
  UI->>AC: poll_device_flow(device_code, interval)
  loop until token or timeout
    AC->>API: POST /login/oauth/access_token
  end
  AC->>KC: store_token(token)
  AC->>GH: status()
  AC-->>UI: AuthStatus{signedIn:true}
```

#### 2) Commit Execution (Single / Queue)

```mermaid
sequenceDiagram
  autonumber
  participant UI as Composer / Queue Confirm
  participant TS as src/lib/tauri.ts
  participant BC as commands::backdated_commit
  participant CM as git::commit::backdated_commit
  participant ST as git::run::run_git(_with_env)
  participant GIT as git CLI
  participant PS as commands::push
  participant WS as workspaceStore rescan

  UI->>TS: backdated_commit({repo, files, message, date})
  TS->>BC: invoke("backdated_commit")
  BC->>CM: do_commit(args)
  CM->>ST: git add -- repo files
  ST->>GIT: git add ...
  CM->>ST: git commit + GIT_*_DATE env
  ST->>GIT: git commit ...
  CM->>ST: rev-parse --short HEAD
  ST->>GIT: git rev-parse ...
  CM-->>BC: CommitResult{commit,branch}
  BC-->>TS: commit result

  alt pushAfterCommit and has remote
    UI->>TS: push({repo})
    TS->>PS: invoke("push")
    PS->>GIT: git push [remote branch] --porcelain
  end
  UI->>WS: scan_repo(repo)  // refresh staged changes and graph inputs
```

#### 3) Repo Scan + Graph Query

```mermaid
flowchart TB
  subgraph RepoScan["Repository scan path"]
    A["scan_repo(path)"]
    B["if path missing: NotARepo error"]
    C["run_git: rev-parse --is-inside-work-tree"]
    D["run_git: rev-parse --show-toplevel (canonical root)"]
    E["run_git: metadata reads (branch, head, commit count, timestamps, user)"]
    F["run_git: remote list + default branch resolver"]
    G["run_git: status --porcelain=v1 -z --untracked-files=all"]
    H["parse_status(raw status)"]
    I["run_git: diff HEAD --numstat -z"]
    J["parse_numstat_z(raw numstat)"]
    K["augment_stats + fs metadata (mtime, LOC)"]
    L["RepoInfo DTO"]
    M["UI repo state + file table + queue guards"]
  end

  subgraph GraphFlow["Graph data path"]
    N["useCommitLog(activeRepoPath)"]
    O["commit_log(repo, limit, skip)"]
    P["command: git_log(repo, limit, skip)"]
    Q["run_git: log --all --date-order --max-count/--skip --pretty=format"]
    R["parse_log() + parse_refs()"]
    S["Commit[] DTO"]
    T["CommitGraph + lane renderer + pagination"]
    U["Optional hover/expand"]
    V["commit_details(repo, hash)"]
    W["run_git: diff-tree --root --numstat --name-status"]
    X["parse_numstat_z + parse_name_status_z"]
    Y["CommitDetails DTO"]
  end

  A --> B
  B --> C --> D --> E
  D --> F
  E --> G --> H
  G --> I --> J --> K
  H --> K
  F --> K
  K --> L --> M
  M --> N
  N --> O --> P --> Q --> R --> S --> T
  T --> U --> V --> W --> X --> Y
```

#### 4) Heatmap Data

```mermaid
sequenceDiagram
  autonumber
  participant Heatmap as Heatmap
  participant Query as HeatmapQuery
  participant TS as IPC Client
  participant Cmd as commands::contribution_calendar
  participant GithubMod as github::contribution_calendar
  participant Resolver as github::resolve_source
  participant GhCli as gh CLI
  participant GraphQL as GitHub GraphQL
  participant Keyring as keyring token store
  participant Composer as CommitComposer
  participant VueQuery as vue-query client

  Heatmap->>Query: useContributions(year)
  Query->>TS: contributionCalendar(year)
  TS->>Cmd: invoke("contribution_calendar", {year})
  Cmd->>GithubMod: contribution_calendar(year)
  GithubMod->>Resolver: resolve_source()
  alt gh authenticated
    Resolver->>GhCli: gh auth status
    GhCli-->>Resolver: status ok
    Resolver->>GhCli: gh api graphql query
  else fallback token
    Resolver->>Keyring: load_token()
    Keyring-->>Resolver: token or none
    Resolver->>GraphQL: bearer_auth query
  end
  Resolver-->>GithubMod: ContributionCalendar DTO
  GithubMod-->>Cmd: ContributionCalendar
  Cmd-->>TS: ContributionCalendar
  TS-->>Query: payload
  Query-->>Heatmap: render 7-row grid + year tabs

  Note over Composer,VueQuery: refresh after commit/push
  Composer->>TS: backdated_commit(...) and optional push(...)
  Composer->>VueQuery: invalidateQueries(['contributions'])
  VueQuery->>Query: refetch with active year
```

