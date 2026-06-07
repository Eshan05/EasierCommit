# EasierCommit

<div align="center">

  <h3 align="center">Desktop App For Granular Commits</h3>

  <p>
    EasierCommit lets you stage and commit from multiple local repositories at once, queue planned commits, and inspect history from a single dashboard with a GitHub-aware workflow.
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

## 🧪 Additional Notes

- `.env` configuration is not required for core usage.
- The project is intended to run against local Git repositories and your own GitHub identity.
- Contributions are welcome!
