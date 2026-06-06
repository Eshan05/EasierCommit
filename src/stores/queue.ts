import { defineStore } from 'pinia'
import { computed, ref, watch } from 'vue'

export interface QueueFile {
  path: string
  mtimeMs: number | null
  additions: number
  deletions: number
  indexStatus: string
  worktreeStatus: string
  staged: boolean
  untracked: boolean
}

export interface QueueRepo {
  path: string
  name: string
  files: QueueFile[]
}

export interface QueueItem {
  id: string
  date: string
  time: string
  message: string
  repos: QueueRepo[]
}

export const useQueueStore = defineStore('queue', () => {
  const items = ref<QueueItem[]>([])

  const totalCommits = computed(() =>
    items.value.reduce((n, item) => n + item.repos.length, 0),
  )
  const totalFiles = computed(() =>
    items.value.reduce((n, item) => n + item.repos.reduce((m, repo) => m + repo.files.length, 0), 0),
  )
  const queuedEntries = computed(() =>
    items.value.flatMap((item) =>
      item.repos.flatMap((repo) =>
        repo.files.map((file) => ({ item, repo, file })),
      ),
    ),
  )

  function add(item: Omit<QueueItem, 'id'>) {
    items.value.push({ id: crypto.randomUUID(), ...item })
  }

  function update(id: string, patch: Partial<Pick<QueueItem, 'date' | 'time' | 'message'>>) {
    const item = items.value.find((entry) => entry.id === id)
    if (item) Object.assign(item, patch)
  }

  function move(id: string, toIndex: number) {
    const fromIndex = items.value.findIndex((entry) => entry.id === id)
    if (fromIndex < 0 || toIndex < 0 || toIndex >= items.value.length || fromIndex === toIndex) return
    const [item] = items.value.splice(fromIndex, 1)
    items.value.splice(toIndex, 0, item)
  }

  function remove(id: string) {
    items.value = items.value.filter((entry) => entry.id !== id)
  }

  function removeFile(itemId: string, repoPath: string, filePath: string) {
    const item = items.value.find((entry) => entry.id === itemId)
    if (!item) return
    item.repos = item.repos
      .map((repo) =>
        repo.path === repoPath
          ? { ...repo, files: repo.files.filter((file) => file.path !== filePath) }
          : repo,
      )
      .filter((repo) => repo.files.length > 0)
    if (item.repos.length === 0) remove(itemId)
  }

  function removeFileEverywhere(repoPath: string, filePath: string) {
    for (const item of [...items.value]) removeFile(item.id, repoPath, filePath)
  }

  function queuedForFile(repoPath: string, filePath: string) {
    return queuedEntries.value.filter((entry) => entry.repo.path === repoPath && entry.file.path === filePath)
  }

  function clear() {
    items.value = []
  }

  const STORAGE_KEY = 'easiercommit.queue'
  function normalizeFile(file: QueueFile | string): QueueFile {
    if (typeof file !== 'string') return file
    return {
      path: file,
      mtimeMs: null,
      additions: 0,
      deletions: 0,
      indexStatus: ' ',
      worktreeStatus: ' ',
      staged: false,
      untracked: false,
    }
  }

  function normalizeItem(item: QueueItem): QueueItem {
    return {
      ...item,
      repos: item.repos.map((repo) => ({
        ...repo,
        files: repo.files.map((file) => normalizeFile(file as QueueFile | string)),
      })),
    }
  }

  function restore() {
    try {
      const raw = localStorage.getItem(STORAGE_KEY)
      if (!raw) return
      const parsed = JSON.parse(raw) as QueueItem[]
      if (Array.isArray(parsed)) items.value = parsed.map(normalizeItem)
    } catch {
      items.value = []
    }
  }

  watch(
    items,
    () => {
      try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(items.value))
      } catch {
        /* storage unavailable */
      }
    },
    { deep: true },
  )

  restore()

  return {
    items,
    totalCommits,
    totalFiles,
    queuedEntries,
    add,
    update,
    move,
    remove,
    removeFile,
    removeFileEverywhere,
    queuedForFile,
    clear,
  }
})
