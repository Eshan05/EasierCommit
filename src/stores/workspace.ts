import { defineStore } from 'pinia'
import { computed, ref, watch } from 'vue'

import { backdatedCommit, pickFolders, push, scanRepo } from '@/lib/tauri'
import { messageOf } from '@/lib/errors'
import type { RepoInfo } from '@/types/git'

export type RepoStatus = 'scanning' | 'ready' | 'committing' | 'pushing' | 'error'

/** Quick-sort keys for the Source Control file list. */
export type SortKey = 'name' | 'extension' | 'nesting' | 'modified' | 'loc' | 'changes'
export interface ActiveSort { k: SortKey; dir: 1 | -1 }
/** Canonical chip order; index aligns with the 1–6 keyboard shortcuts. */
export const SORT_KEYS: SortKey[] = ['name', 'extension', 'nesting', 'modified', 'loc', 'changes']

export interface WorkspaceRepo {
  /** Canonical work-tree root (set from scan). */
  path: string
  name: string
  info: RepoInfo | null
  status: RepoStatus
  error: string | null
  /** Selected change paths (relative to the repo root). */
  selected: string[]
}

function basename(p: string): string {
  return p.split(/[\\/]/).filter(Boolean).pop() || p
}

export const useWorkspaceStore = defineStore('workspace', () => {
  const repos = ref<WorkspaceRepo[]>([])
  const hiddenRepoPaths = ref<string[]>([])
  /** Path of the repo whose graph is shown in the main pane. */
  const activeRepoPath = ref<string>('')

  // ── Quick sort (state lives here so the app header can host the chips) ──
  const sorts = ref<ActiveSort[]>([{ k: 'name', dir: 1 }])
  const MAX_SORTS = 2
  const defaultDir = (k: SortKey): 1 | -1 =>
    k === 'name' || k === 'extension' || k === 'nesting' ? 1 : -1
  /** Each press cycles a chip: off → default dir → flipped → off. Adding a third
   *  active sort drops the oldest, so at most two ever apply. */
  function cycleSort(k: SortKey) {
    const s = sorts.value.find((x) => x.k === k)
    if (!s) {
      sorts.value.push({ k, dir: defaultDir(k) })
      if (sorts.value.length > MAX_SORTS) sorts.value.shift()
    } else if (s.dir === defaultDir(k)) {
      s.dir = (s.dir === 1 ? -1 : 1) as 1 | -1
    } else {
      sorts.value = sorts.value.filter((x) => x.k !== k)
    }
  }

  const activeRepo = computed<WorkspaceRepo | null>(
    () => repos.value.find((r) => r.path === activeRepoPath.value) ?? repos.value[0] ?? null,
  )

  const totalSelected = computed(() =>
    repos.value.reduce((n, r) => n + r.selected.length, 0),
  )
  /** Repos that have a selection AND sit on a non-default branch (won't count). */
  const offDefaultBranch = computed(() =>
    repos.value.filter(
      (r) =>
        r.selected.length > 0 &&
        r.info?.defaultBranch &&
        r.info.currentBranch &&
        r.info.currentBranch !== r.info.defaultBranch,
    ),
  )

  function find(path: string) {
    return repos.value.find((r) => r.path === path)
  }

  function isRepoHidden(path: string): boolean {
    return hiddenRepoPaths.value.includes(path)
  }

  function toggleRepoHidden(path: string) {
    if (isRepoHidden(path)) hiddenRepoPaths.value = hiddenRepoPaths.value.filter((p) => p !== path)
    else hiddenRepoPaths.value = Array.from(new Set([...hiddenRepoPaths.value, path]))
  }

  async function loadRepo(entry: WorkspaceRepo) {
    entry.status = 'scanning'
    entry.error = null
    try {
      const info = await scanRepo(entry.path)
      const prevPath = entry.path
      entry.info = info
      entry.path = info.path // canonical toplevel
      entry.name = info.name
      // Keep the active pointer valid if the path just canonicalized.
      if (activeRepoPath.value === prevPath) activeRepoPath.value = info.path
      if (prevPath !== info.path && hiddenRepoPaths.value.includes(prevPath)) {
        hiddenRepoPaths.value = hiddenRepoPaths.value.map((path) => path === prevPath ? info.path : path)
      }
      // Drop selections that no longer exist as changes.
      const present = new Set(info.changes.map((c) => c.path))
      entry.selected = entry.selected.filter((p) => present.has(p))
      entry.status = 'ready'
    } catch (e) {
      entry.error = messageOf(e)
      entry.status = 'error'
    }
  }

  async function addFolders() {
    const paths = await pickFolders()
    const added: string[] = []
    for (const path of paths) {
      if (find(path)) continue
      repos.value.push({
        path,
        name: basename(path),
        info: null,
        status: 'scanning',
        error: null,
        selected: [],
      })
      added.push(path)
    }
    // Focus the first newly opened repo if nothing is active yet.
    if (!activeRepoPath.value && added.length) activeRepoPath.value = added[0]
    // Load via the reactive proxy from the array — mutating the pre-push object
    // reference bypasses reactivity (UI stays stuck on "scanning"). Run in
    // parallel so multiple folders scan at once.
    await Promise.all(
      added.map((path) => {
        const entry = find(path)
        return entry ? loadRepo(entry) : Promise.resolve()
      }),
    )
  }

  async function rescan(path: string) {
    const entry = find(path)
    if (entry) await loadRepo(entry)
  }

  function remove(path: string) {
    repos.value = repos.value.filter((r) => r.path !== path)
    hiddenRepoPaths.value = hiddenRepoPaths.value.filter((p) => p !== path)
    if (activeRepoPath.value === path) activeRepoPath.value = repos.value[0]?.path ?? ''
  }

  function setActive(path: string) {
    activeRepoPath.value = path
  }

  function toggleFile(path: string, file: string) {
    const entry = find(path)
    if (!entry) return
    const i = entry.selected.indexOf(file)
    if (i >= 0) entry.selected.splice(i, 1)
    else entry.selected.push(file)
  }

  function selectFiles(path: string, files: string[]) {
    const entry = find(path)
    if (!entry) return
    entry.selected = Array.from(new Set(files))
  }

  function addSelectedFiles(path: string, files: string[]) {
    const entry = find(path)
    if (!entry) return
    entry.selected = Array.from(new Set([...entry.selected, ...files]))
  }

  function clearRepoSelection(path: string) {
    const entry = find(path)
    if (entry) entry.selected = []
  }

  function clearSelection() {
    for (const r of repos.value) r.selected = []
  }

  /**
   * Commit each repo's selected files with the given backdated date + message,
   * push (if it has a remote), then rescan. Returns how many repos succeeded.
   */
  async function commitSelected(date: string, message: string): Promise<number> {
    const targets = repos.value.filter((r) => r.selected.length > 0)
    let committed = 0
    for (const repo of targets) {
      repo.status = 'committing'
      repo.error = null
      try {
        await backdatedCommit({ repo: repo.path, files: repo.selected, message, date })
        if (repo.info?.hasRemote) {
          repo.status = 'pushing'
          await push({ repo: repo.path })
        }
        repo.selected = []
        await loadRepo(repo) // refresh changes + back to 'ready'
        committed++
      } catch (e) {
        repo.error = messageOf(e)
        repo.status = 'error'
      }
    }
    return committed
  }

  // ── Persistence: remember opened folders across launches ──
  const REPOS_KEY = 'easiercommit.openRepos'
  const ACTIVE_KEY = 'easiercommit.activeRepo'
  const HIDDEN_KEY = 'easiercommit.hiddenRepos'

  function persist() {
    try {
      localStorage.setItem(REPOS_KEY, JSON.stringify(repos.value.map((r) => r.path)))
      localStorage.setItem(ACTIVE_KEY, activeRepoPath.value)
      localStorage.setItem(HIDDEN_KEY, JSON.stringify(hiddenRepoPaths.value))
    } catch {
      /* storage unavailable */
    }
  }

  async function restore() {
    let paths: unknown = []
    let savedActive = ''
    try {
      paths = JSON.parse(localStorage.getItem(REPOS_KEY) ?? '[]')
      savedActive = localStorage.getItem(ACTIVE_KEY) ?? ''
      const hidden = JSON.parse(localStorage.getItem(HIDDEN_KEY) ?? '[]')
      hiddenRepoPaths.value = Array.isArray(hidden) ? hidden.filter((path): path is string => typeof path === 'string') : []
    } catch {
      paths = []
      hiddenRepoPaths.value = []
    }
    if (!Array.isArray(paths)) return

    for (const path of paths) {
      if (typeof path === 'string' && !find(path)) {
        repos.value.push({
          path,
          name: basename(path),
          info: null,
          status: 'scanning',
          error: null,
          selected: [],
        })
      }
    }
    if (savedActive && find(savedActive)) activeRepoPath.value = savedActive
    else if (!activeRepoPath.value && repos.value.length) {
      activeRepoPath.value = repos.value[0].path
    }
    // Scan in parallel via the reactive proxy (never the pre-push object).
    await Promise.all(
      repos.value
        .filter((r) => !r.info)
        .map((r) => {
          const entry = find(r.path)
          return entry ? loadRepo(entry) : Promise.resolve()
        }),
    )
    persist() // store the canonical (post-scan) paths
  }

  // Save whenever the open set or active selection changes.
  watch([() => repos.value.map((r) => r.path).join('\n'), activeRepoPath, () => hiddenRepoPaths.value.join('\n')], persist)

  restore()

  return {
    repos,
    hiddenRepoPaths,
    activeRepoPath,
    sorts,
    cycleSort,
    activeRepo,
    isRepoHidden,
    toggleRepoHidden,
    setActive,
    totalSelected,
    offDefaultBranch,
    addFolders,
    rescan,
    remove,
    toggleFile,
    selectFiles,
    addSelectedFiles,
    clearRepoSelection,
    clearSelection,
    commitSelected,
  }
})
